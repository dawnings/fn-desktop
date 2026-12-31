import {createRoot} from 'react-dom/client'
import {GlassLayer} from './upstream/glass-layer'

// Keep native event handlers, button identity, disabled state and keyboard semantics.
const low=matchMedia('(prefers-reduced-transparency: reduce), (forced-colors: active), (prefers-contrast: more)')
const reduced=matchMedia('(prefers-reduced-motion: reduce)')
const buttons=[...document.querySelectorAll('header>button, #keyboard, #expand, .pad [data-do=Select], [data-do=Home], [data-do=Back], #commit, #put, #transport [data-do=toggle]')]
function mount(button){
  const icon=button.querySelector('path')?.getAttribute('d')
  const label=button.dataset.do==='toggle'?null:button.textContent
  button.dataset.glassHost=''
  const root=createRoot(button)
  return ()=>root.render(<>
    {!low.matches && <GlassLayer backdrop="aside,header,dialog,.panel #detail" except="svg,input,textarea,form" surface="liquid" material={button.id==='put'?'tinted':'clear'} tint={.38} swell={!reduced.matches} pull={!reduced.matches}/>}
    {icon?<svg aria-hidden="true" viewBox="0 0 24 24"><path d={icon}/></svg>:label}
  </>)
}
const controls=buttons.map(mount)
if(document.documentElement.classList.contains('panel')){
 const attach=()=>{for(const b of document.querySelectorAll('button.primary:not([data-glass-host])')){
  const draw=mount(b);controls.push(draw);draw()
 }}
 new MutationObserver(attach).observe(document.body,{childList:true,subtree:true})
 attach()
}
function refresh(){for(const draw of controls)draw()}
for(const query of [low,reduced])query.addEventListener('change',refresh)
refresh()
