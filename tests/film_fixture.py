"""Local test account and generated files only."""
from pathlib import Path
from hashlib import md5,sha256
from urllib.parse import parse_qs,unquote
import json

def respond(h):
    def send(data, mime="application/json", cookie=False):
        if not isinstance(data,bytes):
            data=json.dumps(dict(code=0,data=data)).encode()
        h.send_response(200)
        h.send_header("Content-Type",mime)
        if cookie:
            h.send_header("Set-Cookie","gate=test; Path=/; HttpOnly")
        h.send_header("Content-Length",str(len(data)))
        h.end_headers()
        h.wfile.write(data)
    if h.path=="/access_code_verify":
        assert h.headers.get("x-access-code")=="MTIzNA=="
        return send(b"",cookie=True)
    if not Path("without-gate").exists() and h.headers.get("Cookie")!="gate=test":
        return send(b"<input id='access-code-input'>","text/html")
    raw=h.rfile.read(int(h.headers.get("content-length",0)))
    if not h.headers.get("Authx"):return send(b'{"code":5000,"msg":"invalid sign"}')
    parts=parse_qs(h.headers["Authx"])
    digest=lambda s:md5(s.encode()).hexdigest()
    assert parts["sign"][0]==digest("_".join(["test",h.path,parts["nonce"][0],parts["timestamp"][0],digest(unquote(raw.decode())),"fixture"]))
    body=json.loads(raw or b"{}")
    if h.path.endswith("/server/info"):return send({})
    if h.path.endswith("/user/loginByPassword"):
        if Path("without-gate").exists():assert body["username"]=="测试账号🎬"
        assert body["password"]==sha256(b"fixture").hexdigest()
        return send({"token":"fixture"})
    assert h.headers.get("Authorization")=="fixture"
    if h.path.endswith(("/mediadb/list","/item/list")):
        with open("queries.log","a") as trace: print(json.dumps(body),file=trace)
    if h.path.endswith("/item/season"):return send(dict(guid="season",overview="测试剧简介"))
    if h.path.endswith("/mediadb/list"):return send([dict(guid="lib",title="剧集")])
    if h.path.endswith("/item/list"):
        if body.get("parent_guid")=="season":
            return send(dict(total=2,list=[dict(guid=f"ep{n}",type="Episode",parent_guid="season",episode_number=n,title="选集验证") for n in [2,1]]))
        assert body["ancestor_guid"]=="lib"
        if "tags" in body:
            assert body["page_size"]==7 and body["page"]==1
            return send(dict(total=1,list=[dict(guid="season",type="Season",parent_title="测试剧",title="第 1 季",poster="/fixture.jpg")]))
        return send(dict(total=3,list=[dict(guid="season",type="Season",poster="/fixture.jpg")]+[
            dict(guid=f"ep{n}",type="Episode",parent_guid="season",tv_title="测试剧",season_number=1,episode_number=n,title="选集验证",overview="<测试> & $INFO[foo]") for n in [2,1]]))
    if h.path.endswith("/sys/img/fixture.jpg"):return send(Path("var/media/1.jpg").read_bytes(),"image/jpeg")
    if h.path.endswith("/item/ep2"):return send(dict(guid="ep2",play_item_guid="play2"))
    if h.path.endswith("/play/info"):
        assert body["item_guid"]=="play2"
        return send(dict(media_guid="video2"))
    if h.path.endswith("/stream"):
        assert body["media_guid"]=="video2"
        file=Path("external/episode.mp4").resolve()
        return send(dict(file_stream=dict(guid="video2",can_play=1,path=str(file),size=file.stat().st_size)))
    h.send_error(404)
