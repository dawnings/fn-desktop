// SPDX-License-Identifier: GPL-2.0-or-later
#include "FnBridge.h"
#include "interfaces/json-rpc/JSONRPC.h"
#include "utils/JSONVariantParser.h"

#include "ServiceBroker.h"
#include "GUIInfoManager.h"
#include "guilib/GUIComponent.h"
#include "guilib/GUIWindow.h"
#include "guilib/GUIWindowManager.h"
#include "messaging/ApplicationMessenger.h"
#include <chrono>
#include <cerrno>
#include <cstdlib>
#include <cstring>
#include <set>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

namespace FN
{
namespace
{
class LocalClient final : public JSONRPC::IClient, public JSONRPC::ITransportLayer
{
public:
  int GetPermissionFlags() override
  {
    return JSONRPC::ReadData | JSONRPC::ControlPlayback | JSONRPC::Navigate | JSONRPC::ControlGUI;
  }
  int GetAnnouncementFlags() override { return 0; }
  bool SetAnnouncementFlags(int) override { return false; }
  int GetCapabilities() override { return JSONRPC::Response; }
  bool PrepareDownload(const char*, CVariant&, std::string&) override { return false; }
  bool Download(const char*, CVariant&) override { return false; }
};
int listener{-1};
int peer{-1};
std::string path;
using Clock = std::chrono::steady_clock;
Clock::time_point deadline;
// Ask the controller only after focus settles. Network and decoding never run
// in this callback. The filename is local and the ID is opaque.
void UpdateArt()
{
  static Clock::time_point next, settled;
  static std::string previous;
  static bool requested = false;
  const auto now = Clock::now();
  if (now < next)
    return;
  next = now + std::chrono::milliseconds(160);
  const char* catalog = std::getenv("FN_CATALOG");
  auto* gui = CServiceBroker::GetGUI();
  if (!catalog || !gui)
    return;
  auto& wm = gui->GetWindowManager();
  const int window = wm.GetActiveWindow();
  if (window != 11201 && window != 11204)
  {
    previous.clear();
    return;
  }
  auto* home = wm.GetWindow(10000);
  if (!home)
    return;
  auto& info = gui->GetInfoManager();
  const auto id = info.GetLabel(info.TranslateString(window == 11201 ?
      "Container(9300).ListItem.Property(artid)" :
      "Container(9400).ListItem.Property(artid)"), window);
  if (id != previous)
  {
    home->SetProperty("fnart", "");
    previous = id;
    settled = now + std::chrono::milliseconds(320);
    requested = false;
  }
  if (id.size() != 64 || id.find_first_not_of("0123456789abcdef") != std::string::npos ||
      !home->GetProperty("fnart").asString().empty())
    return;
  const auto file = std::string(catalog) + ".art/" + id + ".jpg";
  if (access(file.c_str(), R_OK) == 0)
  {
    home->SetProperty("fnart", file);
    return;
  }
  if (requested || now < settled)
    return;
  const auto target = std::string(catalog) + ".sock";
  sockaddr_un addr{};
  if (target.size() >= sizeof(addr.sun_path))
    return;
  addr.sun_family = AF_UNIX;
  std::strcpy(addr.sun_path, target.c_str());
  const auto fd = socket(AF_UNIX, SOCK_DGRAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
  if (fd >= 0)
  {
    const auto msg = "@" + id;
    requested = sendto(fd, msg.data(), msg.size(), MSG_NOSIGNAL,
                       reinterpret_cast<sockaddr*>(&addr), sizeof(addr)) == 65;
    close(fd);
  }
}

}

void Start()
{
  const char* name = std::getenv("FN_PLAYER_SOCKET");
  sockaddr_un addr{};
  if (!name || *name != '/' || std::strlen(name) >= sizeof(addr.sun_path) || listener >= 0)
    return;
  addr.sun_family = AF_UNIX;
  std::strcpy(addr.sun_path, name);
  listener = socket(AF_UNIX, SOCK_SEQPACKET | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
  if (listener < 0)
    return;
  // The launcher owns a private 0700 directory and handles stale sockets.
  if (bind(listener, reinterpret_cast<sockaddr*>(&addr), sizeof(addr)) != 0)
  {
    Stop();
    return;
  }
  path = name;
  if (listen(listener, 8) != 0)
    Stop();
}

void Stop()
{
  if (peer >= 0)
    close(peer);
  if (listener >= 0)
    close(listener);
  peer = listener = -1;
  if (!path.empty())
    unlink(path.c_str());
  path.clear();
}

// Single nonblocking packet per frame. Never wait for a controller or run a
// worker during teardown. Release the peer before any nested GUI message loop.
void Pump()
{
  if (listener < 0)
    return;
  UpdateArt();
  if (peer < 0)
  {
    peer = accept4(listener, nullptr, nullptr, SOCK_CLOEXEC | SOCK_NONBLOCK);
    if (peer < 0)
      return;
    ucred cred{};
    socklen_t size = sizeof(cred);
    if (getsockopt(peer, SOL_SOCKET, SO_PEERCRED, &cred, &size) || cred.uid != geteuid())
    {
      close(peer);
      peer = -1;
      return;
    }
    deadline = Clock::now() + std::chrono::milliseconds(500);
  }
  char packet[16384];
  const auto n = recv(peer, packet, sizeof(packet), MSG_TRUNC);
  if (n < 0 && errno == EAGAIN && Clock::now() < deadline)
    return;
  const int fd = peer;
  peer = -1;
  if (n > 0 && n <= static_cast<ssize_t>(sizeof(packet)))
  {
    static const std::set<std::string> methods{
        "Application.GetProperties", "Application.SetVolume", "Player.GetActivePlayers",
        "Player.GetProperties", "Player.GetItem", "Player.Open", "Player.PlayPause",
        "Player.Stop", "Player.Seek", "Playlist.Clear", "Playlist.Add", "Player.SetAudioStream",
        "Player.SetSubtitle", "Input.Up", "Input.Down", "Input.Left", "Input.Right",
        "Input.SendText", "Input.Select", "Input.Home", "Input.Back", "GUI.GetProperties"};
    const std::string request(packet, n);
    CVariant obj;
    if (CJSONVariantParser::Parse(request, obj) && obj.isObject())
    {
      const auto method = obj["method"].asString();
      if (method == "Fn.Refresh" || method == "Fn.Unavailable")
      {
        CServiceBroker::GetAppMessenger()->PostMsg(TMSG_EXECUTE_BUILT_IN, -1, -1, nullptr,
            method == "Fn.Refresh" ? "ReloadSkin()" : "Notification(肥牛影视,原片不可用，请检查账号和共享目录权限)");
        constexpr char ack[] = R"({"jsonrpc":"2.0","id":1,"result":"OK"})";
        send(fd, ack, sizeof(ack)-1, MSG_NOSIGNAL);
      }
      else if (methods.count(method) || method == "Fn.Display")
      {
        // Expose only fixed display labels, never arbitrary skin expressions.
        static const std::string display = R"json({"jsonrpc":"2.0","id":1,"method":"XBMC.GetInfoLabels","params":{"labels":["System.ScreenResolution","System.SupportedHDRTypes","VideoPlayer.HdrType","Player.Process(videofps)","Player.Process(videodecoder)"]}})json";
        LocalClient client;
        const auto result = JSONRPC::CJSONRPC::MethodCall(
            method == "Fn.Display" ? display : request, &client, &client);
        send(fd, result.data(), result.size(), MSG_NOSIGNAL);
      }
    }
  }
  close(fd);
}
}
