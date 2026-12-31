"""End-to-end navigation in a private kiosk compositor, no Kodi window codes."""
from pathlib import Path
import time
import subprocess
import shutil

def shot(name):
    if not shutil.which("weston-screenshooter"):
        return
    time.sleep(.25)
    Path("testshots").mkdir(exist_ok=True)
    subprocess.run(["weston-screenshooter"], check=True,timeout=6)
    next(Path(".").glob("wayland-screenshot*.png")).replace(f"testshots/{name}.png")

def volume(api,value,allowed,name):
    log=Path("tmp/desktop/compositor.log")
    offset=len(log.read_text())
    api("control", action="volume", value=value)
    until(lambda:api("state").get("volume")==value,"volume failed")
    until(lambda:f"volume overlay={str(allowed).lower()}" in log.read_text()[offset:],"volume overlay policy")
    time.sleep(.25)
    shot(name)


def until(condition, label):
    for _ in range(80):
        if condition():
            return
        time.sleep(.25)
    raise AssertionError(label)

def run(api):
    def key(action):
        api("control", action=action)
        time.sleep(.5)

    until(lambda:Path("tmp/desktop/shell.sock.keys").exists(),"remote not ready")
    until(lambda:api("state")["status"]=="idle","Kodi not idle")
    def field(kind,old=None):
        until(lambda:(f:=api("input")) and f["kind"]==kind and f!=old,kind+" focus")
        result=api("input")
        assert set(result)=={"label","session","focus","kind","route","action"}
        return result
    def fill(f,value,done=True,stale=False):
        try:
            api("control",action="text",text=value,done=done,session=f["session"],focus=f["focus"])
        except AssertionError as e:
            if stale and e.args[0][0]==422:return
            raise
        assert not stale,"stale text accepted"
    import os
    subprocess.run(["bash","/tmp/input-client.sh"],check=True)
    for raw in [False,True]:
        client=subprocess.Popen(["test-client/client"]+(["raw"] if raw else []),
            env=dict(os.environ,WAYLAND_DISPLAY=str(Path("tmp/desktop/display/exclusive-native").resolve())))
        target=field("manual" if raw else "password")
        assert target["route"]==("keys" if raw else "v3")
        if raw:
            fill(target,"中文",stale=True)
            api("control",action="text",session=target["session"],focus=target["focus"],manual=True,text="a")
        else:
            fill(target,"中文🎬",False)
        assert client.wait(timeout=6)==0
        until(lambda:not api("input"),"client focus remained")
        fill(target,"stale",stale=True)
    Path("etc/tv-sign.json").write_text('{"prefix":"test","extra":"fixture"}')
    key("Home")
    key("Select")
    gate=field("code")
    shot("login-code")
    fill(gate,"1234",False)
    gate2=field("code",gate)
    shot("login-masked")
    key("Select")
    user=field("username")
    fill(gate2,"stale",stale=True)
    fill(user,'测试账号🎬')
    password=field("password")
    fill(password,"fixture",False)
    password2=field("password",password)
    shot("login-password")
    key("Up")
    user=field("username")
    fill(password2,"stale",stale=True)
    fill(user,"测试账号🎬")
    fill(field("password"),"fixture")
    until(lambda:api("film-status")["state"]=="ready","gated login")
    until(lambda:Path("queries.log").exists() and len(Path("queries.log").read_text().splitlines())==2,"gated first shelf")
    time.sleep(.8)
    key("Home")
    Path("queries.log").unlink()
    fill(user,"stale",stale=True)
    assert not api("input")
    api("film-access",action="logout")
    Path("without-gate").touch()
    key("Select")
    fill(field("username"),"测试账号🎬")
    fill(field("password"),"fixture")
    until(lambda:api("film-status")["state"]=="ready","native login")
    until(lambda:Path("queries.log").exists() and len(Path("queries.log").read_text().splitlines())==2,"first shelf")
    time.sleep(.8)
    shot("after-login")
    assert not api("input")
    key("Home")
    api("film-access",action="logout")
    Path("without-gate").unlink()
    Path("etc/tv-sign.json").unlink()
    Path("queries.log").unlink()
    print("Remote keyboard, Chinese, focus rejection, gated and direct login OK",flush=True)
    origin=api("film-origin")["origin"]
    assert api("film-access",action="probe")["state"]=="access"
    assert api("film-access",action="probe",origin=origin,code="1234")["state"]=="setup"
    assert api("film-access",action="login",origin=origin,username="test",password="fixture",
               sign=dict(prefix="test",extra="fixture"))["onDemand"] is True
    until(lambda:api("film-status")["state"]=="ready","film login failed")
    time.sleep(1)
    assert not Path("queries.log").exists(),"login must not scan libraries"
    shot("home")
    key("Home")
    key("Select")
    time.sleep(1)
    assert len(Path("queries.log").read_text().splitlines())==2,"only libraries and first shelf"
    volume(api,53,True,"film-volume")
    for action in ["Select","Select","Right","Select"]:
        key(action)
    until(lambda:api("state").get("title","").startswith("第 2 集"),"Slint episode playback")
    time.sleep(1)
    assert len(Path("queries.log").read_text().splitlines())==3,"only selected season"
    volume(api,65,True,"film-playing")
    key("Back")
    until(lambda:api("state")["status"]=="idle","back from episode")
    key("Home")
    assert api("live",m3u=Path("var/media/channels.m3u").read_text())["count"]==2
    time.sleep(1)
    key("Right")
    key("Select")
    time.sleep(1)
    volume(api,74,False,"live-exclusive")
    key("Select")
    until(lambda:api("state").get("title")=="Channel A","open live")
    time.sleep(1)
    volume(api,46,False,"live-playing")
    key("next")
    until(lambda:api("state").get("title")=="Channel B","channel change")
    key("Back")
    until(lambda:api("state")["status"]=="idle","stop channel")
    time.sleep(1)
    key("Select")
    until(lambda:api("state").get("title")=="Channel B","restore focused channel")
    key("Home")
    until(lambda:api("state")["status"]=="idle","leave application")
    print("Slint episode, live, channel focus and Home OK",flush=True)
