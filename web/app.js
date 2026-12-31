const $=s=>document.querySelector(s), all=s=>document.querySelectorAll(s)
const paths={
 bluetooth:'M5 6l14 12-7 4V2l7 4L5 18',
 network:'M2 8q10-9 20 0M5 12q7-6 14 0M8 16q4-4 8 0M12 20h.01',
 apps:'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
 pulse:'M2 12h5l3-9 4 18 3-9h5',
 refresh:'M20 10a8 8 0 1 0 0 5M20 4v6h-6',
 play:'M7 4L20 12L7 20Z',
 keyboard:'M2 5h20v14H2zM6 9h.1m4 0h.1m4 0h.1m4 0h.1M6 12h.1m4 0h.1m4 0h.1m4 0h.1M8 15h8',
 screen:'M3 4h18v13H3z M8 21h8m-4-4v4',gear:'M4 6h16M4 12h16M4 18h16M8 4v4m8 2v4m-7 2v4',
 expand:'M4 9V4h5m6 0h5v5m0 6v5h-5M9 20H4v-5',
 up:'M6 15l6-6 6 6',down:'M6 9l6 6 6-6',left:'M15 6l-6 6 6 6',right:'M9 6l6 6-6 6',
 home:'M3 10l9-7 9 7v10H3zM10 20v-6h4v6',back:'M9 5l-6 6 6 6M3 11h11q7 0 7 8',
 sound:'M3 9h4l6-5v16l-6-5H3zM16 9q3 3 0 6m3-9q6 6 0 12',
 folder:'M2 5h7l2 2h11v12H2zM2 10h20',list:'M3 6h12M3 11h9M3 16h6M15 12v9l7-4.5z',
 live:'M3 7h18v14H3zM8 3l4 4 4-4m-6 8v6l5-3z',
 cast:'M3 10V4h18v15h-7M3 14a6 6 0 0 1 6 6M3 18a2 2 0 0 1 2 2'}
all('[data-i]').forEach(el=>el.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+paths[el.dataset.i]+'"/></svg>')
let state={},itemCount=0,page='home',errorTimer,polling=false,again=false
const greeting='电视已就绪'
const themes=['跟随系统','浅色','深色'], dark=matchMedia('(prefers-color-scheme: dark)')
function theme(){const t=localStorage.fnTheme||themes[0];document.documentElement.classList.toggle('dark',t===themes[2]||t===themes[0]&&dark.matches)}
dark.onchange=theme;theme()
function warn(msg){let a=$('[role=alert]');a.textContent=msg;a.hidden=false;clearTimeout(errorTimer);errorTimer=setTimeout(()=>a.hidden=true,3800)}
async function api(path,data){
 const res=await fetch('api/'+path,data?{method:'POST',headers:{'X-Fn-Desktop':'1','Content-Type':'application/json'},body:JSON.stringify(data)}:{})
 if(!res.ok)throw Error(res.status===422?'请先在电视上选中输入框':res.status===403?'需要管理员权限':res.status===409?'当前无法执行此操作':'未能确认操作，请检查播放器')
 if(res.status!==202)return res.json()
}
async function send(action,id,value,ids){
 try{await api('control',{action,id,value,ids});if(action==='open'||action==='queue')show('home')}
 catch(e){warn(e.message)}
 setTimeout(poll,350)
}
const time=s=>Math.floor(s/60)+':'+String(s%60).padStart(2,'0')
const hero=$('.hero'),art=$('#art')
art.onload=()=>{
 if(art.getAttribute('src')!=='api/cover/'+state.cover)return
 art.hidden=false
 const canvas=document.createElement('canvas')
 canvas.width=canvas.height=1
 const ctx=canvas.getContext('2d')
 if(!ctx)return
 ctx.drawImage(art,0,0,1,1)
 const [r,g,b]=ctx.getImageData(0,0,1,1).data
 document.documentElement.style.setProperty('--ambient','rgb('+[r,g,b].join(',')+')')
}
function paint(s){
 state=s
 const on=!['offline','error'].includes(s.status),active=!!s.kind,live=s.kind==='live'
 hero.dataset.mode=live?'live':active?'media':'idle'
 const cover=s.kind==='video'&&/^[a-f0-9]{64}$/.test(s.cover)?s.cover:''
 if((art.dataset.cover||'')!==cover){
  art.hidden=true;art.dataset.cover=cover
  document.documentElement.style.removeProperty('--ambient')
  if(cover)art.src='api/cover/'+cover
  else art.removeAttribute('src')
 }
 $('#connection').textContent=on?'已连接':s.status==='error'?'读取失败':'播放器离线'
 $('#connection').classList.toggle('ok',on)
 $('#state').textContent=({unknown:'播放状态未知',playing:'正在播放',paused:'已暂停',idle:'肥牛桌面 · 未在播放',offline:'等待 Kodi 启动',error:'控制器读取失败'})[s.status]
 $('#title').textContent=s.title||({video:'视频',audio:'音乐',picture:'照片'})[s.kind]||(on?greeting:'等待电视连接')
 if(live)$('#state').textContent=[s.status==='paused'?'直播已暂停':'正在直播',s.current,s.next&&'接下来 '+s.next].filter(Boolean).join(' · ')
 $('#visual').textContent=({video:'视频',live:'肥牛直播',picture:'照片'})[s.kind]||'显示器与 HDR'
 $('#soundValue').textContent=s.volume==null?'音量未知':'播放器音量 '+s.volume+'%'
 $('#playing').hidden=!active;$('#transport').hidden=false
 const track=s.duration>0&&!live
 $('progress').hidden=!track
 if(track)$('progress').value=100*s.position/s.duration
 $('#elapsed').textContent=track?time(s.position)+' / '+time(s.duration):live?'直播':''
 const keys=$('#transport').children
 keys[0].dataset.do=live?'prev':'rewind';keys[0].textContent=live?'上一台':'−10s'
 keys[2].dataset.do=live?'next':'forward';keys[2].textContent=live?'下一台':'+10s'
 keys[1].ariaLabel=!active?'播放':s.status==='paused'?'继续':'暂停'
 all('[data-do]').forEach(b=>b.disabled=!on||(!active&&b.parentElement.id==='transport'))
 $('#volume').disabled=s.volume==null
 if(s.volume!=null&&!$('#volume').matches(':active'))$('#volume').value=s.volume
 all('[data-id]').forEach(b=>b.classList.toggle('selected',b.dataset.id===s.id))
}
async function poll(){
 if(polling){again=true;return}
 polling=true
 try{paint(await api('state'))}catch(e){paint({status:'error'});if(e.message.includes('权限'))warn(e.message)}
 finally{polling=false;if(again){again=false;poll()}}
}
let queueKind='audio'
const queues={audio:new Set(),picture:new Set()}
const management=new Map()
function launchSettings(id){
 const url=management.get(id)
 if(url)window.open(url,'_blank','noopener,noreferrer')
 else warn('管理入口不可用，请检查应用状态')
}
function show(p){
 $('#detail>.row .icon')?.remove()
 $('main').dataset.view=p
 page=p;$('#home').hidden=p!=='home';$('#detail').hidden=p==='home'
 $('#detail h2').textContent=({bluetooth:'蓝牙外设',network:'网络',diagnostics:'系统诊断',manage:'应用管理',music:'肥牛音乐',files:'肥牛文件管理器',queue:'连播',cast:'投放',settings:'设置',screen:'显示输出',sound:'声音'})[p]
 const body=$('#body');body.replaceChildren();body.scrollTop=0
 if(p==='home'){desktopApps().catch(()=>{});return}
 function button(text,fn){let b=document.createElement('button');b.textContent=text;b.onclick=fn;body.append(b);return b}
 if(p==='manage'){
  const section=card(body,'apps','桌面应用')
  for(const el of all('#appList [data-app]')){
   const id=el.dataset.app
   const b=node(section,'button','appLink',el.textContent)
   if(management.has(id))b.onclick=()=>launchSettings(id)
   else if(el.tagName==='BUTTON')b.dataset.page=id
   else b.disabled=true
   if(id==='live')node(b,'small',null,channelCount)
  }
  if(!section.querySelector('button'))node(section,'p','empty','暂无已注册应用')
  button('连播',()=>{}).dataset.page='queue'
  button('投放 · AirPlay 与 DLNA',()=>{}).dataset.page='cast'
 }else if(p==='network'||p==='bluetooth'){
  const panel=card(body,p,p==='network'?'网络接口':'蓝牙控制器')
  iconButton($('#detail>.row'),'refresh','重新检测',()=>show(p))
  readDevices(panel,p)
 }else if(p==='diagnostics'){
  const panel=card(body,'pulse','运行状态')
  line(panel,'播放器',$('#connection').textContent)
  line(panel,'播放状态',$('#state').textContent)
  line(panel,'桌面应用',String(all('#appList [data-app]').length))
  line(panel,'媒体条目',String(itemCount))
  button('导出诊断信息',exportReport)
 }else if(p==='settings'){
  const appearance=card(body,'gear','网页配色')
  const choices=node(appearance,'div','segments')
  for(let t of themes){
   const choice=node(choices,'button',null,t)
   choice.classList.toggle('selected',t===(localStorage.fnTheme||themes[0]))
   choice.onclick=()=>{localStorage.fnTheme=t;theme();show(p)}
  }
  for(const [id] of management){const tile=all('[data-app]').find(x=>x.dataset.app===id);if(tile)button(tile.textContent+'设置',()=>launchSettings(id))}
  button('播放目录授权',()=>filmRoots(body))
  button('导出诊断信息',exportReport)
 }else if(['music','files'].includes(p)){
  browse(body,p==='music'?'audio':p)
 }else if(p==='queue'){
  const selection=queues[queueKind]
  const row=document.createElement('div');row.className='segments';body.append(row)
  for(const [k,label] of [['audio','临时歌单'],['picture','照片轮播']]){
   const b=button(label,()=>{queueKind=k;show(p)})
   b.classList.toggle('selected',k===queueKind);row.append(b)
  }
  const play=button('',()=>send('queue',undefined,undefined,[...selection]))
  function count(){play.textContent='开始播放 · 已选 '+selection.size+' 项';play.disabled=!selection.size}
  count()
  browse(body,queueKind,selection,count)
 }else if(p==='sound'||p==='screen'){
  if(p==='sound')body.textContent='播放器音量可通过遥控器调整。'
  else displayInfo(body)
  if(state.kind==='video'||state.kind==='live')button(p==='sound'?'切换音轨':'切换字幕',()=>send(p==='sound'?'audio':'subtitle'))
 }else body.textContent='本版本尚未接入 AirPlay 和 DLNA。'
}
$('#expand').onclick=()=>{let expanded=$('aside').classList.toggle('full');$('#expand').ariaLabel=expanded?'收起遥控器':'展开遥控器'}
$('#volume').onchange=e=>send('volume',undefined,Number(e.target.value))
document.onclick=e=>{let b=e.target.closest('button');if(!b)return;if(b.dataset.page)show(b.dataset.page);if(b.dataset.do)send(state.kind==='live'&&state.fullscreen?({Up:'next',Down:'prev'}[b.dataset.do]||b.dataset.do):b.dataset.do)}
function exportReport(){
   const a=document.createElement('a')
   a.href=URL.createObjectURL(new Blob([JSON.stringify({version:'0.6.0-1',player:'Kodi 21.3',status:state.status,kind:state.kind,count:itemCount})]))
   a.download='fn-desktop.json';a.click();setTimeout(()=>URL.revokeObjectURL(a.href),1000)
}
async function readDevices(panel,p){
 let d={}
 try{d=await api('devices')}catch{}
 $('#btValue').textContent=d.bluetooth?.length?d.bluetooth.length+' 个控制器':d.bluetooth?'未检测到控制器':'状态未知'
 $('#netValue').textContent=d.network?.length?d.network.filter(n=>n.state==='up').length+' 个接口已启用':d.network?'未检测到接口':'状态未知'
 if(!panel?.isConnected)return
 if(!d[p]?.length)node(panel,'p','empty',$(p==='network'?'#netValue':'#btValue').textContent)
 else if(p==='network')for(const n of d.network)line(panel,n.name,({up:'已启用',down:'未启用',dormant:'休眠'})[n.state]||'未知')
 else for(const name of d.bluetooth)line(panel,name,'已检测到')
 node(panel,'p','note',p==='network'?'接口状态来自系统，无法据此判断互联网是否可用。':'当前仅检测控制器。配对、连接和声音路由尚未接入。')
}
readDevices()
let channelCount='频道数未知'
summary().catch(()=>{})
poll();setInterval(()=>{if(!document.hidden&&!polling)poll()},2500)

const typing=$('#typing'),notice=$('#notice')
let draft=$('#draft'),field=null,dismissed='',reading=false,sending=false,manual=false
const identity=f=>f?f.session+'/'+f.focus:''
function setField(next,force=false){
 const changed=identity(field)!==identity(next)
 if(!force&&!changed)return
 draft.value=''
 field=next
 const secret=['code','password'].includes(next?.kind)
 const el=document.createElement(secret?'input':'textarea')
 el.id='draft';el.maxLength=next?.route==='keys'?128:2048
 el.autocomplete=secret?'new-password':'off';el.autocapitalize='off';el.spellcheck=false
 if(secret)el.type='password'
 else el.rows=3
 el.inputMode=({number:'numeric',email:'email',search:'search'})[next?.kind]||'text'
 el.placeholder=next?'点此输入'+next.label:'请先在电视上选中输入框'
 el.disabled=!next
 el.onblur=()=>{if(secret)setTimeout(()=>{if(!sending&&!typing.matches(':focus-within'))el.value=''},100)}
 draft.replaceWith(el);draft=el
 $('#typing label').textContent=next?next.label+(next.action?' · '+next.action:''):'当前没有可用输入框'
 notice.textContent=next?.route==='keys'?'仅支持美式键盘小写字母、数字和部分符号，无法识别密码框。':secret?'内容已遮罩，提交后清除。':next?.route==='v3'?'在当前光标位置插入文字。':''
 $('#put').disabled=$('#commit').disabled=!next
 $('#keyboard').classList.toggle('active',!!next&&next.route!=='keys')
 if(!next&&typing.open&&!force)typing.close()
 if(next&&next.route!=='keys'&&identity(next)!==dismissed&&!typing.open){
   manual=false;typing.showModal()
 }
}
async function followField(){
 if(reading||sending||document.hidden)return
 reading=true
 try{const f=await api('input');if(!sending)setField(f)}
 catch{if(!sending)setField(null)}
 finally{reading=false}
}
$('#keyboard').onclick=()=>{
 manual=true
 setField(field,true)
 if(!typing.open)typing.showModal()
 draft.focus()
 followField()
}
$('#dismiss').onclick=()=>typing.close()
typing.onclose=()=>{draft.value='';dismissed=identity(field);manual=false}
document.addEventListener('visibilitychange',()=>{if(document.hidden)draft.value='';else followField()})
window.addEventListener('blur',()=>{if(draft.type==='password')draft.value=''})
async function sendText(done){
 if(!field||sending)return
 if(!draft.value.length){notice.textContent='请先输入文字';return}
 if(new TextEncoder().encode(draft.value).length>4000){notice.textContent='内容过长，请缩短后重试';return}
 sending=true
 const target=field
 const controls=typing.querySelectorAll('button,textarea,input')
 controls.forEach(b=>b.disabled=true)
 notice.textContent='发送中…'
 try{
  const result=api('control',{action:'text',text:draft.value,done,session:target.session,focus:target.focus,manual})
  draft.value=''
  await result
  typing.close()
 }catch(e){notice.textContent=e.message}
 finally{controls.forEach(b=>b.disabled=false);sending=false;setTimeout(followField,100)}
}
typing.oncancel=e=>{if(sending)e.preventDefault()}
$('#put').onclick=()=>sendText(false)
$('#commit').onclick=()=>sendText(true)
followField();setInterval(followField,650)
async function filmRoots(body){
 if($('#rootPicker'))return
 const panel=document.createElement('div'),hint=document.createElement('p')
 panel.id='rootPicker';panel.append(hint);body.prepend(panel)
 hint.textContent='正在读取应用授权…'
 try{
  const roots=await api('film-roots')
  hint.textContent=roots.length?'只选择允许这台电视播放的共享目录。保存后下次播放生效。':'尚未授权共享目录。请在应用中心为肥牛桌面授予目录读取权限，然后重启应用。'
  if(!roots.length){
   if(body.closest('.sheet')){
    hint.className='empty';hint.textContent='暂无可用目录，请在应用中心授权后重启应用。'
   }
   return
  }
  const list=node(panel,'div','limited')
  for(const root of roots){
   const label=document.createElement('label'),box=document.createElement('input')
   box.type='checkbox';box.checked=root.selected;box.value=root.id
   label.append(box,document.createTextNode(root.name));list.append(label)
  }
  filterRows(panel,list,'搜索目录')
  const save=document.createElement('button')
  save.textContent='保存直读目录';panel.append(save)
  save.onclick=async()=>{
   save.disabled=true
   try{
    const ids=[...panel.querySelectorAll('input:checked')].map(el=>el.value)
    const {count}=await api('film-roots',ids)
    hint.textContent='已启用 '+count+' 个直读目录'
   }catch{hint.textContent='保存失败，请检查授权和配置目录权限'}
   finally{save.disabled=false}
  }
 }catch{hint.textContent='无法读取目录授权'}
}

function node(parent,tag,cls,text){
 const el=document.createElement(tag)
 if(cls)el.className=cls
 if(text!=null)el.textContent=text
 parent.append(el)
 return el
}
function card(parent,key,title){
 const section=node(parent,'section','sheet')
 const head=node(section,'h3',null,title)
 head.insertAdjacentHTML('afterbegin','<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+paths[key]+'"/></svg>')
 return section
}
function line(parent,label,value){
 const row=node(parent,'div','line')
 node(row,'span',null,label)
 return node(row,'b',null,value)
}
async function summary(){
 const data=await api('browse?kind=summary')
 itemCount=data.count
 channelCount=data.channels+' 个频道'
 return data
}
function iconButton(parent,key,name,action){
 const b=node(parent,'button','icon')
 b.type='button';b.title=b.ariaLabel=name;b.onclick=action
 b.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+paths[key]+'"/></svg>'
 return b
}
async function displayInfo(body){
 const panel=node(body,'section','sheet output')
 const top=node(panel,'div','outputTop')
 node(top,'div','monitor')
 const desc=node(top,'div')
 const size=node(desc,'b',null,'正在检测…')
 const mode=node(desc,'small')
 iconButton($('#detail>.row'),'refresh','重新检测',()=>show('screen'))
 try{
  const data=await api('display')
  if(!panel.isConnected)return
  const raw=data.resolution||''
  const match=raw.match(/(\d+)x(\d+)/i)
  const hz=raw.match(/@\s*([\d.]+) Hz/)
  size.textContent=match?match[1]+' × '+match[2]:raw||'未检测到画面'
  mode.textContent=['Kodi',raw.includes('Full screen')?'全屏':''].filter(Boolean).join(' · ')
  line(panel,'刷新率',Number(hz?.[1])?Number(hz[1])+' Hz':'—')
  line(panel,'Kodi 报告的 HDR 能力',data.supported||'—')
  line(panel,'片源帧率',data.sourceFps>0?data.sourceFps+' fps':'—')
  line(panel,'视频解码器',data.decoder||'—')
  line(panel,'当前片源 HDR',data.source||'—')
  line(panel,'HDR 输出信号',data.outputHdr||'—')
  const more=node(panel,'details','note')
  node(more,'summary',null,'关于输出状态')
  node(more,'small',null,'— 表示设备或播放器未报告。Wayland 无法确认 HDMI 实际输出的 HDR 信号。')
  const ports=card(body,'cast','显示接口')
  if(!data.outputs.length){
   node(ports,'div','empty','未检测到可读取的 HDMI 或 DP 接口')
  }else{
   const list=node(ports,'div','limited')
   data.outputs.forEach(p=>line(list,p.name,({connected:'已连接',disconnected:'未连接'}[p.status]||'—')+(p.enabled==='enabled'?' · 已启用':'')))
   filterRows(ports,list,'搜索接口')
  }
 }catch{size.textContent='无法读取显示状态'}
}
function filterRows(parent,list,hint){
 if(list.children.length<7)return
 const field=node(parent,'input','search')
 field.type='search';field.placeholder=field.ariaLabel=hint
 list.before(field)
 const none=node(parent,'small',null,'没有匹配项')
 none.hidden=true
 field.oninput=()=>{
  for(const el of list.children)el.hidden=!el.textContent.toLowerCase().includes(field.value.trim().toLowerCase())
  none.hidden=!!list.querySelector(':scope > :not([hidden])')
  list.scrollTop=0
 }
}
const views=new Map()
function browse(body,kind,selection,count){
 const key=page+kind
 const view=views.get(key)||{q:'',page:1,scroll:0}
 views.set(key,view)
 const panel=node(body,'section','results')
 const input=node(panel,'input','search')
 input.type='search';input.placeholder=input.ariaLabel=kind==='live'?'搜索频道或分组':'搜索名称、艺人或媒体库'
 input.value=view.q
 const nav=node(panel,'div','pager')
 const total=node(nav,'small')
 const prev=node(nav,'button',null,'‹');prev.ariaLabel='上一页'
 const jump=node(nav,'input');jump.type='number';jump.min=1;jump.ariaLabel='跳转页码'
 const pages=node(nav,'span')
 const next=node(nav,'button',null,'›');next.ariaLabel='下一页'
 const list=node(panel,'div','hits')
 list.onscroll=()=>{if(list.isConnected)view.scroll=list.scrollTop}
 let seq=0,timer
 async function render(){
  const token=++seq
  if(!panel.isConnected)return
  try{
   const data=await api('browse?'+new URLSearchParams({kind,q:view.q,page:view.page}))
   if(!panel.isConnected||token!==seq)return
   view.page=data.page
   total.textContent='共 '+data.total+' 项'
   jump.value=data.page;jump.max=data.pages;pages.textContent='/ '+data.pages
   prev.disabled=data.page===1;next.disabled=data.page===data.pages
   list.replaceChildren()
   if(!data.total)list.textContent=view.q?'没有匹配项':kind==='live'?'暂无频道，请在右上角导入 M3U。':'暂无可用媒体'
   for(const x of data.rows){
    const b=node(list,'button')
    node(b,'b',null,x.title)
    if(x.group||x.artist)node(b,'small',null,x.group||x.artist)
    if(selection){
     b.classList.toggle('selected',selection.has(x.id))
     b.onclick=()=>{
      if(selection.has(x.id))selection.delete(x.id)
      else if(selection.size<24)selection.add(x.id)
      else return warn('每次最多选择 24 项')
      b.classList.toggle('selected',selection.has(x.id));count()
     }
    }else{
     b.dataset.id=x.id;b.classList.toggle('selected',x.id===state.id);b.onclick=()=>send('open',x.id)
    }
   }
   list.scrollTop=view.scroll
  }catch{if(token===seq)list.textContent='读取失败'}
 }
 function move(n){clearTimeout(timer);view.page=n;view.scroll=0;render()}
 prev.onclick=()=>move(view.page-1);next.onclick=()=>move(view.page+1)
 jump.onchange=()=>move(Math.max(1,Math.min(+jump.max,Math.trunc(+jump.value))))
 jump.onkeydown=e=>{if(e.key==='Enter')jump.blur()}
 input.oninput=()=>{seq++;clearTimeout(timer);view.q=input.value;view.page=1;view.scroll=0;timer=setTimeout(render,220)}
 render()
}

async function desktopApps(){
 const apps=await api('apps')
 $('#appList').replaceChildren();$('#apps').hidden=false
 $('#appValue').textContent=apps.length+' 个应用 · 连播与投放'
 management.clear()
 const pages={files:'files',settings:'settings'}
 for(const a of apps){
  if(a.management===true&&/^[a-z0-9][a-z0-9-]{0,63}$/.test(a.id))management.set(a.id,'/app/fn-desktop-'+a.id+'/')
  const el=document.createElement(management.has(a.id)||Object.hasOwn(pages,a.id)?'button':'span')
  const icon=document.createElement('i')
  const name=document.createElement('span')
  name.textContent=a.name
  const key=({files:'folder',film:'play',music:'note',live:'live',settings:'gear'})[a.id]||'screen'
  const d=({play:'M7 4L20 12L7 20Z',note:'M9 18V5L20 3V16M9 18A3 3 0 1 1 3 18A3 3 0 1 1 9 18M20 16A3 3 0 1 1 14 16A3 3 0 1 1 20 16'})[key]||paths[key]
  icon.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+d+'"/></svg>'
  el.dataset.app=a.id
  el.append(icon,name)
  if(management.has(a.id))el.onclick=()=>launchSettings(a.id)
  else if(Object.hasOwn(pages,a.id))el.onclick=()=>show(pages[a.id])
  $('#appList').append(el)
 }
}
desktopApps().catch(()=>{$('#appList').textContent='暂时无法读取应用'})

const incoming=new URLSearchParams(location.search).get('path')
if(incoming){
 history.replaceState(null,'',location.pathname)
 const dialog=node(document.body,'dialog','pathPrompt')
 node(dialog,'h2',null,'在电视上播放')
 node(dialog,'p',null,incoming.split('/').pop())
 const keys=node(dialog,'div','keys')
 node(keys,'button',null,'取消').onclick=()=>dialog.close()
 const open=node(keys,'button','selected','播放')
 open.onclick=async()=>{
  open.disabled=true
  try{await api('control',{action:'openPath',path:incoming});dialog.close();poll()}
  catch{dialog.querySelector('p').textContent='播放失败，请检查共享目录授权、当前用户读取权限和播放器状态。'}
  finally{open.disabled=false}
 }
 dialog.showModal()
}
