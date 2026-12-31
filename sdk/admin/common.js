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
function iconButton(parent,key,name,action){
 const b=node(parent,'button','icon')
 b.type='button';b.title=b.ariaLabel=name;b.onclick=action
 b.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+paths[key]+'"/></svg>'
 return b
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

const page=location.pathname.split('/')[2].replace(/^fn-desktop-/,''),body=$('#body'),state={}
const ask=async msg=>confirm(msg)
function show(){location.reload()}
function warn(msg){$('.status').textContent=msg}
function offline(){warn('应用未连接，请刷新后重试')}
async function requestJSON(url,data){
 const res=await fetch(url,data===undefined?{}:{method:'POST',headers:{'Content-Type':'application/json','X-Fn-App':'1','X-Fn-Desktop':'1'},body:JSON.stringify(data)})
 if(!res.ok)throw Error(res.status===403?'需要管理员权限':'操作未完成，请检查应用和配置')
 if(res.status!==202)return res.json()
}
function api(path,data){return path==='config'?requestJSON('/app/fn-desktop-'+page+'/api/config',data):requestJSON('/app/fn-desktop/api/'+path,data)}
function summary(){return Promise.resolve()}
function send(action,id){api('control',{action,id}).catch(offline)}
document.documentElement.classList.toggle('dark',matchMedia('(prefers-color-scheme:dark)').matches)
function field(el,label,val,choices){
 const wrap=node(el,'label',null,label)
 const input=node(wrap,choices?'select':'input')
 if(choices)for(const [id,title] of choices)input.add(new Option(title,id))
 input.value=val??''
 return input
}
