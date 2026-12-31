// Pin upstream 64e81488d06060c6e5d3a4625a25d8fcf31afc0b. Keep the gateway CSP:
// serve upstream styles in the existing CSS response, without an inline <style>.
import {build} from 'esbuild'
import {readFileSync, writeFileSync} from 'node:fs'
import {createRequire} from 'node:module'
const require=createRequire(import.meta.url)
const options={bundle:true,jsx:'automatic',define:{'process.env.NODE_ENV':'"production"'}}
const css=await build({...options,stdin:{contents:"export {GLASS_CSS} from './upstream/glass-layer'",resolveDir:process.cwd()},platform:'node',write:false,packages:'external'})
const exports={}
new Function('module','require',css.outputFiles[0].text)(exports,require)
writeFileSync('../glass.css',exports.exports.GLASS_CSS)
const license=['upstream','node_modules/react','node_modules/react-dom','node_modules/scheduler'].map(s=>readFileSync(s+'/LICENSE','utf8')).join('\n')
await build({...options,entryPoints:['mount.jsx'],minify:true,outfile:'../glass.js',banner:{js:'/*!\n'+license+'*/'},plugins:[{name:'static-css',setup(b){
  b.onLoad({filter:/glass-layer\.tsx$/},({path})=>({contents:readFileSync(path,'utf8').replaceAll('<GlassStyles />',''),loader:'tsx'}))
}}]})
