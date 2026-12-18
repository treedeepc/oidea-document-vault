const fs=require('fs'),assert=require('node:assert/strict')
const {chromium}=require('playwright')
async function test(){
 const b=await chromium.launch({channel:'msedge',headless:true})
 try{
 const page=await b.newPage();await page.goto('data:text/html,fixture')
 page.on('console',m=>{if(m.type()==='error')console.log(m.text().slice(0,140))})
 for(const [w,h,restore,old] of [[452,354,false,true],[500,382,false],[500,276,true],[500,312,false],[500,240,true],[452,354,false],[320,162,false],[320,240,true],[320,162,true],[320,260,false],[420,280,false]]){
 const file=old?process.argv[2]:'web/password.html'
 if(!file)continue
 const pageHtml=fs.readFileSync(file,'utf8')
 const mock='<script>window.openidea={onMessage:fn=>window.receive=fn,postMessage:msg=>parent.postMessage(msg,"*"),dialog:{close:()=>parent.postMessage("closed","*")}};</script>'
 await page.setContent('<iframe sandbox="allow-scripts" style="border:0" width="'+w+'" height="'+h+'"></iframe>')
 const hint=restore&&h!==240?'我的第一辆车 <b>文字</b>':''
 await page.evaluate(({pageHtml,mock,restore,hint})=>{
 window.received=[]
 const iframe=document.querySelector('iframe')
 window.onmessage=e=>{
  if(e.data==='ready')iframe.contentWindow.postMessage(JSON.stringify({path:'/home/user/'+('子目录/').repeat(45)+'mod.rs',token:'test',restore,hint}),'*')
  else window.received.push(e.data)
 }
 iframe.srcdoc=pageHtml.replace('<script>',mock+'<script>window.onmessage=e=>receive(e.data);')
 },{pageHtml,mock,restore,hint})
 const f=page.frames()[1]
 await f.waitForSelector('#go:enabled',{timeout:3000})
 const pwd=f.locator('#pwd'),again=f.locator('#repeat'),go=f.locator('#go')
 if(old){
  await pwd.fill('123456789012'); await again.fill('123456789012'); await go.click()
  console.log('old submissions:',await page.evaluate(()=>received.length))
  continue
 }
 assert.equal(await f.locator('#hintRow').isVisible(),!restore)
 assert.equal(await f.locator('#hintText').isVisible(),!!hint)
 if(hint)assert.equal(await f.locator('#hintText').textContent(),'密码提示：'+hint)
 await pwd.fill('12345');await go.click()
 assert.match(await f.locator('#msg').innerText(),/6/)
 await pwd.fill('123456')
 if(!restore){
  await again.fill('123457');await go.click()
  assert.match(await f.locator('#msg').innerText(),/不一致/)
  await again.fill('123456')
  for(const v of ['123456','前123456后','１２３ ４５６']){
   await f.locator('#hint').fill(v); await go.click()
   assert.match(await f.locator('#msg').innerText(),/完整密码/)
   assert.equal(await page.evaluate(()=>received.length),0)
  }
  await f.locator('#hint').fill('第一所学校')
 }
 await go.click()
 await page.waitForFunction(()=>received.length===1,null,{timeout:2000})
 assert.equal(await page.evaluate(()=>received[0]),'test\n123456\n'+(restore?'':'第一所学校'))
 await f.evaluate(()=>receive(JSON.stringify({error:'操作失败，请检查文件。'.repeat(20)})))
 const shape=await f.evaluate(()=>[innerWidth,innerHeight,document.documentElement.scrollWidth,document.documentElement.scrollHeight,Math.round(document.getElementById('go').getBoundingClientRect().bottom)])
 console.log(restore?'restore':'encrypt',shape)
 if(w===500&&h!==312&&h>255)await page.locator('iframe').screenshot({path:'target/'+(restore?'restore':'protect')+'.png'})
 assert.ok(shape[2]<=w&&shape[3]<=h&&shape[4]<=h)
 await pwd.fill('中文1234');if(!restore)await again.fill('中文1234')
 await pwd.press('Enter')
 await page.waitForFunction(()=>received.length===2,null,{timeout:2000})
 await f.evaluate(()=>receive('done'))
 await page.waitForFunction(()=>received[2]==='closed',null,{timeout:2000})
 }
 for(const [settings,saved,restore] of [[true,false,false],[true,true,false],[false,true,false],[false,true,true]]){
  const html=fs.readFileSync('web/password.html','utf8')
  await page.setViewportSize({width:500,height:settings?322:restore?276:382})
  await page.goto('data:text/html,fixture')
  await page.setContent(html.replace('<script>','<script>window.sent=[];window.openidea={onMessage:f=>window.receive=f,postMessage:m=>sent.push(m),dialog:{close:()=>{}}}</script><script>'))
  await page.evaluate(m=>receive(JSON.stringify(m)),{settings,saved,restore,path:'/project/test.md',token:'test',hint:restore?'earlier':'',defaultHint:restore?'':'school'})
  const click=id=>page.locator('#'+id).click()
  const fill=async()=>{await page.fill('#pwd','123456');if(!restore)await page.fill('#repeat','123456')}
  assert.ok(await page.evaluate(()=>document.documentElement.scrollHeight<=innerHeight))
  if(settings&&saved){
   assert.equal(await page.inputValue('#hint'),'school')
   await page.fill('#hint','new hint')
   await click('go')
   assert.equal(await page.evaluate(()=>sent[1]),'test\nhint\nnew hint')
   await page.evaluate(()=>{sent.pop();receive(JSON.stringify({error:'retry'}))})
   await click('clear')
   assert.deepEqual(await page.evaluate(()=>sent),['ready'])
   await click('clear')
   assert.equal(await page.evaluate(()=>sent[1]),'test\nclear\n')
  }else if(settings){
   await fill();await click('go')
   assert.equal(await page.evaluate(()=>sent[1]),'test\nset\n123456\nschool')
  }else if(restore){
   assert.ok(await page.locator('#pwd').isVisible())
   assert.ok(await page.locator('#mode').isHidden())
   assert.equal(await page.inputValue('#pwd'),'')
   assert.equal(await page.locator('#hintText').textContent(),'密码提示：earlier')
   await click('go')
   assert.deepEqual(await page.evaluate(()=>sent),['ready'])
   await fill();await click('go')
   assert.equal(await page.evaluate(()=>sent[1]),'test\n123456\n')
   await page.evaluate(()=>receive(JSON.stringify({error:'密码错误'})))
   assert.equal(await page.inputValue('#pwd'),'')
   assert.ok(await page.locator('#mode').isHidden())
  }else{
   assert.ok(await page.locator('#pwd').isHidden())
   await click('go')
   assert.equal(await page.evaluate(()=>sent[1]),'test\n\nschool')
   await page.evaluate(()=>receive(JSON.stringify({error:'error'})))
   await click('mode')
   await fill();await click('go')
   assert.equal(await page.evaluate(()=>sent[2]),'test\n123456\n')
  }
 }
 console.log('Global password dialog checks passed')
 }finally{await b.close()}
}
test().catch(e=>{console.error(e);process.exitCode=1})
