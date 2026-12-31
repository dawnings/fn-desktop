from pathlib import Path
import subprocess
from slint import until,shot
exec(Path('/tmp/playback.py').read_text().split('assert {app')[0])
def key(s):
    send(s)
    time.sleep(.4)
def focus():
    rows=Path("tmp/desktop/compositor.log").read_text().splitlines()
    return next((s for s in reversed(rows) if s.startswith("focus ")),"")
def apps():
    return [a["id"] for a in api("apps")]
def home():
    until(lambda:"Home" in focus() and api("input")==None,"desktop")
def check_clean():
    lines=subprocess.check_output(["ps","-eo","stat,user,comm"],text=True).splitlines()
    assert not [s for s in lines if len(s.split())>2 and s.split()[1] in ('daemon','www-data') and any(s.endswith(' '+name) for name in ('surface','fn-test-client','moonlight','timeout','sleep'))],lines
until(lambda:Path("tmp/desktop/shell.sock.keys").exists(),"shell")
assert apps()==["files","settings","stream","arcade"],apps()
home()
key("Right");key("Right");key("Select")
until(lambda:"Exclusive" in focus(),"exclusive")
time.sleep(.45)
shot("stream")
key("Select")
until(lambda:api("input") and api("input")["label"]=="串流主机","text")
f=api("input")
send("text",session=f["session"],focus=f["focus"],text="test.local",done=True)
time.sleep(.6)
key("Down");key("Select")
shot("pair")
time.sleep(2.6)
shot("list")
for case in ["home","normal","network","crash","timeout"]:
    if case!="home":
        key("Select");key("Down");key("Select");key("Select");time.sleep(.6)
    for _ in range({"home":0,"normal":0,"network":1,"crash":2,"timeout":3}[case]):key("Down")
    key("Select")
    if case in ("home","normal","network"):
        until(lambda:(d:=api("input")) and d["route"]=="keys","native first frame")
        current=api("input")
        if case=="normal":send("text",session=current["session"],focus=current["focus"],manual=True,text="a")
        if case=="home":
            send("volume",value=41);time.sleep(.7)
            key("Home")
    home()
    if case=="timeout":until(lambda:"first frame timeout" in Path("tmp/desktop/compositor.log").read_text(),"timeout")
    time.sleep(.5)
    check_clean()
    print(case,"OK",flush=True)
try:send("text",session=f["session"],focus=f["focus"],text="stale")
except AssertionError as e:assert e.args[0][0]==422
else:raise AssertionError("stale")
key("Right");key("Select");key("Right")
shot("arcade")
key("Home");home()
send("volume",value=52);time.sleep(.8)
log=Path("tmp/desktop/compositor.log").read_text()
assert "overlay=false" in log and "overlay=true" in log
check_clean()
print("Switch and volume feedback OK")
