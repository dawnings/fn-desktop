function liveImport(body){
 const file=node(body,'input')
 file.type='file';file.hidden=true;file.accept='.m3u,.m3u8';file.ariaLabel='频道文件'
 const upload=node($('#detail>.row'),'button','icon','导入 M3U')
 upload.onclick=()=>file.click()
 file.onchange=async()=>{
  const source=file.files[0]
  if(!source)return
  if(source.size>1048576)return warn('频道文件不能超过 1 MB')
  if(!await ask('将替换已导入的频道列表。请仅使用可信来源，是否继续？')){file.value='';return}
  upload.disabled=true
  try{
   const {count}=await api('live',{m3u:await source.text()})
   views.delete('livelive')
   await summary()
   if(page==='live')show('live')
   warn('已导入 '+count+' 个频道')
  }catch{warn('导入失败，请检查直播应用和 M3U 中的 HTTP(S) 频道')}
  finally{file.value='';upload.disabled=false}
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

liveImport(body);browse(body,'live')
async function sources(){
 const pane=card(body,'network','频道订阅')
 const url=field(pane,'HTTPS 订阅地址','')
 url.type='password';url.autocomplete='off'
 const update=node(pane,'button','primary','更新频道')
 update.onclick=async()=>{
  if(!await ask('将使用订阅内容替换当前频道，是否继续？'))return
  update.disabled=true
  try{await api('live',{subscription:url.value.trim()});url.value='';await summary();show()}
  catch{warn('更新失败，请检查 HTTPS 订阅地址和频道格式')}
  finally{update.disabled=false}
 }
 const guide=card(body,'live','节目单')
 const file=node(guide,'input');file.type='file';file.accept='.xml';file.ariaLabel='导入 XMLTV 节目单'
 const group=node(guide,'div')
 function display(cfg){
  url.placeholder=cfg.subscribed?'已保存，留空更新':'https://…'
  group.replaceChildren()
  const rows=node(group,'div','limited')
  if(!cfg.programs.length){node(rows,'p','empty','尚未导入节目单，支持 1 MB 以内的 XMLTV 文件。');return}
  for(const [channel,start,title] of cfg.programs){
   const time=String(start||'').replace(/^(\d{4})(\d\d)(\d\d)(\d\d)(\d\d)\d\d/,'$1-$2-$3 $4:$5')
   node(rows,'div','line',[channel,time,title].join(' · '))
  }
  filterRows(group,rows,'搜索频道或节目')
 }
 file.onchange=async()=>{
  const f=file.files[0];if(!f)return
  if(f.size>1048576)return warn('节目单不能超过 1 MB')
  try{display(await api('config',{xml:await f.text()}))}catch{warn('无法导入节目单')}
  finally{file.value=''}
 }
 display(await api('config'))
}
sources().catch(offline)
