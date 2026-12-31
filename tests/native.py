"""Drive the same Kodi actions as a remote, without a web renderer."""
import json
import socket
import sys
import http.client
import time

def call(method, **params):
    with socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET) as s:
        s.settimeout(6)
        s.connect(sys.argv[1])
        s.send(json.dumps(dict(jsonrpc='2.0',id=1,method=method,params=params)).encode())
        result = json.loads(s.recv(65536))
        assert 'error' not in result, result
        return result['result']

def window(expected):
    for _ in range(40):
        actual=call('GUI.GetProperties', properties=['currentwindow'])['currentwindow']['id']
        if actual==expected:
            print('Native window', actual,flush=True)
            time.sleep(.5)
            return
        time.sleep(.3)
    raise AssertionError((expected,actual))

def type_text(done, status):
    conn=http.client.HTTPConnection("localhost")
    conn.sock=socket.socket(socket.AF_UNIX)
    conn.sock.settimeout(6)
    conn.sock.connect("/tmp/pkg/app/app.sock")
    headers={"X-Trim-Userid":"1000","X-Trim-Isadmin":"true","X-Fn-Desktop":"1","Content-Type":"application/json"}
    conn.request("POST","/app/fn-desktop/api/control",json.dumps(dict(action="text",text="中文 🎬 & + / '",done=done)),headers)
    res=conn.getresponse()
    assert res.status==status,(res.status,res.read())
    conn.close()

window(10000)
type_text(False,422)
call('Input.Up')
time.sleep(.5)
call('Input.Select')
window(10103)
type_text(False,202)
window(10103)
type_text(True,202)
window(10000)
print("Keyboard OK",flush=True)
call('Input.Down')
time.sleep(.5)
call('Input.Select')
window(11201)
call('Input.Select')
time.sleep(.6)
call('Input.Select')
window(11204)
call('Input.Select')
for _ in range(40):
    players=call('Player.GetActivePlayers')
    if players and players[0]['type']=='video':
        print('FnPlay video OK',flush=True)
        call('Player.Stop',playerid=players[0]['playerid'])
        break
    time.sleep(.3)
else:
    raise AssertionError('native movie did not start')
time.sleep(1)
call('Input.Home')
window(10000)
for steps, target in [(1,11203),(1,11200)]:
    for _ in range(steps):
        call('Input.Right')
        time.sleep(.45)
    call('Input.Select')
    window(target)
    if target==11203:
        call('Input.Select')
        window(12005)
        call('Player.Stop',playerid=1)
        time.sleep(1)
        print("Native live fullscreen OK",flush=True)
    call('Input.Home')
    window(10000)

def gateway(path, data=None):
    conn=http.client.HTTPConnection("localhost")
    conn.sock=socket.socket(socket.AF_UNIX)
    conn.sock.settimeout(12)
    conn.sock.connect("/tmp/pkg/app/app.sock")
    headers={"X-Trim-Userid":"1000","X-Trim-Isadmin":"true","X-Fn-Desktop":"1","Content-Type":"application/json"}
    conn.request("POST" if data is not None else "GET","/app/fn-desktop/api/"+path,json.dumps(data) if data is not None else None,headers)
    res=conn.getresponse()
    assert res.status==200,(res.status,res.read())
    result=json.loads(res.read())
    conn.close()
    return result

roots=gateway("film-roots")
assert len(roots)==1 and roots[0]["selected"]
assert gateway("film-roots",[roots[0]["id"]])["count"]==1
origin=gateway("film-origin")["origin"]
assert gateway("display").get("resolution"),gateway("display")
alt=gateway("film-origin",dict(previous=origin,origin="http://127.0.0.1:5666/v"))["origin"]
assert gateway("film-origin",dict(previous=alt,origin=origin))["origin"]==origin
print("Display and origin switch OK",flush=True)
assert gateway("film-access",dict(action="probe"))["state"]=="access"
assert gateway("film-access",dict(action="probe",origin=origin,code="1234"))["state"]=="setup"
result=gateway("film-access",dict(action="login",origin=origin,username="test",password="fixture",sign=dict(prefix="test",extra="fixture")))
assert result["state"]=="listing",result
for _ in range(60):
    status=gateway("film-status")
    if status["state"] not in ("listing","posters"):break
    time.sleep(.25)
assert status["state"]=="ready" and status["episodes"]==2 and status["covers"]==1 and status["updated"],status
assert "external/" not in json.dumps(gateway("media"))
print("Signed library and posters OK",flush=True)
time.sleep(2)
call("Input.Home")
window(10000)
call("Input.Select")
window(11201)
call("Input.Select")
time.sleep(.5)
call("Input.Select")
window(11204)
call("Input.Down")
time.sleep(.6)
call("Input.Select")
for _ in range(40):
    s=gateway("state")
    if s["status"]=="playing":break
    time.sleep(.3)
assert s.get("title","").startswith("第 2 集"),s
call("Player.Stop",playerid=1)
time.sleep(1)
call("Input.Home")
window(10000)
print("Native episode direct playback OK",flush=True)
