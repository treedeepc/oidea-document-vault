// Exercise the binary editor in a sandbox matching the IDE's iframe.
const fs = require('node:fs')
const assert = require('node:assert/strict')
const { chromium } = require('playwright')

async function test() {
  const browser = await chromium.launch({channel:'msedge', headless:true})
  try {
    const page = await browser.newPage()
    await page.goto('data:text/html,fixture')
    const markup = fs.readFileSync('web/locked.html','utf8')
    await page.evaluate(html => {
      window.requests = []
      window.onmessage = e => window.requests.push(e.data)
      const frame = document.createElement('iframe')
      frame.setAttribute('sandbox','allow-scripts')
      const bridge = '<script>window.openidea={document:{get:async()=>({name:"notes.oivault"})},postMessage:m=>parent.postMessage(m,"*")}</script>'
      frame.srcdoc = html.replace('<script>',bridge+'<script>')
      document.body.append(frame)
    }, markup)
    await page.waitForFunction(()=>requests.length===1,null,{timeout:4000})
    const frame = page.frames()[1]
    assert.equal(await frame.locator('h1').textContent(),'notes.oivault')
    await page.locator('iframe').evaluate(el=>{el.hidden=true})
    await page.locator('iframe').evaluate(el=>{el.hidden=false})
    await frame.locator('button').click()
    await page.waitForFunction(()=>requests.length===2,null,{timeout:3000})
    assert.deepEqual(await page.evaluate(()=>requests),['unlock','unlock'])
    console.log('Encrypted file opened once and manual retry succeeded')
  } finally {
    await browser.close()
  }
}
test().catch(e=>{ console.error(e);process.exitCode=1 })
