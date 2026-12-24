// A separate, temporary profile for the game's offline browser tests.
import { chromium } from 'playwright-core';
import { mkdir } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
export const scratch=join(tmpdir(),'broto-bravo-verificacao');
export async function browserSession(run, loopback = null) {
  if(loopback && !/^http:\/\/127\.0\.0\.1:\d+$/.test(loopback)) throw Error('Somente HTTP de teste local.');
  await mkdir(scratch,{recursive:true});
  const browser=await chromium.launch({
    executablePath:process.env.CHROME_BIN || '/opt/google/chrome/chrome',
    headless:true,chromiumSandbox:true,
    args:[...(process.env.SPROUTLESS_TEST_GPU==='1'
      // Headless ANGLE/GL can lose every WebGL context when it imports a
      // decoded video frame on Mesa. Keep WebGL on the GPU and decode on CPU.
      ? ['--enable-gpu','--use-angle=gl','--use-gl=angle','--disable-accelerated-video-decode']
      : ['--enable-unsafe-swiftshader','--use-angle=swiftshader']),
      '--disable-background-networking','--renderer-process-limit=2']
  });
  try {
    const context=await browser.newContext({viewport:{width:1280,height:720},offline:!loopback});
    if(loopback) await context.route('**/*', route => {
      const url = new URL(route.request().url());
      return url.origin===loopback ? route.continue() : route.abort();
    });
    const page=await context.newPage();
    const errors=[];
    page.on('pageerror',error=>{console.error(error);errors.push(error.message)});
    page.on('console',message=>{
      if(message.type()==='error') errors.push(message.text());
      if(!message.text().includes('GPU stall')) console.log('chrome',message.type(),message.text().slice(0,700));
    });
    page.on('request',req=>{if(/^https?:/i.test(req.url()) && new URL(req.url()).origin!==loopback)errors.push('Pedido à rede: '+req.url())});
    await run(page,context);
    if(errors.length) throw Error(errors.join('\n'));
  } finally { await browser.close(); }
}
