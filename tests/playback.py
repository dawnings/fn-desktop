"""Run as the controller uid against the isolated headless session."""
import http.client
import json
import socket
import time
import sys

class Gateway(http.client.HTTPConnection):
    def connect(self):
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.settimeout(12)
        self.sock.connect(sys.argv[1])

def api(path, /, **command):
    conn = Gateway("localhost")
    headers = {"X-Trim-Userid": "1000", "X-Trim-Isadmin": "true",
               "Content-Type": "application/json", "X-Fn-Desktop": "1"}
    conn.request("POST" if command else "GET", "/app/fn-desktop/api/" + path,
                 json.dumps(command) if command else None, headers)
    result = conn.getresponse()
    raw = result.read()
    conn.close()
    assert result.status in (200, 202), (result.status, raw, path)
    return json.loads(raw) if raw else None

def wait(**expected):
    for _ in range(24):
        state = api("state")
        if all(state.get(k) == v for k, v in expected.items()):
            print(state, flush=True)
            return state
        time.sleep(.5)
    raise AssertionError((expected, state))

def send(action, **args):
    api("control", action=action, **args)

assert {app["id"] for app in api("apps")}=={"film","files","live","settings"}
from pathlib import Path
if Path("app/fn-shell").exists():
    import slint
    slint.run(api)
send("openPath",path="/tmp/pkg/external/test.mp4")
wait(status="playing")
send("stop")
wait(status="idle")
for path in ["/tmp/pkg/external/episode.mp4","/tmp/pkg/external/../external/test.mp4","/etc/passwd"]:
    try:
        send("openPath",path=path)
    except AssertionError as err:
        assert err.args[0][0]==403,err
    else:
        raise AssertionError("forbidden path accepted")
print("Path playback, ACL and boundary OK")
import os,shutil
if os.getenv("TEST_OPENER"):
    def launch(body,code=200,uid="1000"):
        c=http.client.HTTPConnection("localhost",timeout=12)
        c.sock=socket.socket(socket.AF_UNIX)
        c.sock.connect(os.environ["TEST_OPENER"])
        c.request("POST","/app/fn-desktop-open/api/open",json.dumps(body),{"X-Trim-Userid":uid,"Content-Type":"application/json","X-Fn-Desktop":"1"})
        response=c.getresponse()
        data=response.read()
        c.close()
        assert response.status==code,(response.status,data)
        return json.loads(data) if data else {}
    base=Path("external").resolve()
    path=lambda name:str(base/name)
    movie=path("test.mp4")
    launch({"path":movie},403,"1001")
    launch({"path":path("episode.mp4")},403)
    launch({"paths":[movie]*501},400)
    launch({"path":path("fake.pdf")},400)
    (base/"symlink.mp4").symlink_to(movie)
    assert launch({"path":path("symlink.mp4")})=={"permission":0}
    shutil.copy(movie,path("again.mp4"))
    for ext in ["wav","jpg"]:
        for i,title in enumerate(["one","two"],1):
            shutil.copy(f"var/media/{i}.{ext}",path(title+"."+ext))
    launch({"paths":[movie,path("one.wav")]},400)
    for files in [[movie],[movie],[movie,path("again.mp4"),movie],[path("two.wav"),path("one.wav")],[path("one.jpg"),path("two.jpg")]]:
        payload={"path":movie,"playlist":True} if len(files)==1 else {"paths":files,"playlist":True}
        assert launch(payload)["accepted"]==len(set(files))
        if files[0].endswith(".wav"):
            # ALSA null drains faster than real time. Check actual decoder opens in order.
            log=lambda:Path("tmp/desktop/log/kodi.log").read_text()
            slint.until(lambda:"OpenFile: "+files[1] in log(),"second audio")
            assert log().index("OpenFile: "+files[0]) < log().index("OpenFile: "+files[1])
            wait(status="idle")
            continue
        slint.until(lambda:api("state")["status"] in ["playing","paused"],"media.open "+files[0])
        send("stop")
        wait(status="idle")
    print("File opener ACL, single, replay, mixed rejection and ordered queues OK",flush=True)
item = next(x for x in api("media") if x["title"] == "原片验证")
send("open", id=item["id"])
wait(status="playing", id=item["id"], duration=90)
for _ in range(12):
    probe = api("display")
    if probe.get("sourceFps") and probe.get("decoder"):
        break
    time.sleep(.25)
assert probe.get("sourceFps") and probe["sourceFps"] > 0 and probe.get("decoder"), probe
assert probe["outputHdr"] is None
print("Kodi display probe", probe, flush=True)
send("toggle")
wait(status="paused")
send("toggle")
before = wait(status="playing")
send("forward")
time.sleep(1.5)
after = wait(status="playing")
assert after["position"] >= before["position"] + 7
send("volume", value=37)
wait(volume=37)
send("stop")
wait(status="idle")
photos = [x["id"] for x in api("media") if x["kind"] == "picture"]
if photos:
    send("queue", ids=photos)
    wait(kind="picture")
    send("stop")
    wait(status="idle")
assert api("live",m3u=open("var/media/channels.m3u").read())["count"]==2
time.sleep(2)
channels = [x for x in api("media") if x["kind"] == "live"]
assert len(channels)==2
send("open", id=channels[0]["id"])
wait(status="playing",kind="live",fullscreen=True,title="Channel A",duration=None)
send("next")
wait(status="playing",kind="live",fullscreen=True,title="Channel B")
send("next")
wait(status="playing",kind="live",fullscreen=True,title="Channel A")
send("prev")
wait(status="playing",kind="live",fullscreen=True,title="Channel B")
send("stop")
wait(status="idle")
