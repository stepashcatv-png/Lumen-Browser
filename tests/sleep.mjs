// Exercise the exact guard embedded in Lumen with a minimal document fixture.
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import assert from 'node:assert/strict';
const source = readFileSync(new URL('../src/can_sleep.js', import.meta.url), 'utf8');
function check({ edited=false, fields=[], media=[], readyState='complete', pictureInPictureElement=null, activeElement=null }={}) {
  return runInNewContext(source, {
    window: { __lumenEdited: edited },
    document: { readyState, activeElement, pictureInPictureElement,
      querySelectorAll: selector => selector === "audio,video" ? media : fields },
  });
}
assert.equal(check(),true);
assert.equal(check({edited:true}),false);
assert.equal(check({readyState:'loading'}),false);
assert.equal(check({activeElement:{isContentEditable:true}}),false);
assert.equal(check({pictureInPictureElement:{}}),false);
assert.equal(check({media:[{paused:false,ended:false}]}),false);
assert.equal(check({media:[{paused:true,ended:true}]}),true);
assert.equal(check({fields:[{type:'checkbox',checked:true,defaultChecked:false}]}),false);
assert.equal(check({fields:[{type:'text',value:'note',defaultValue:''}]}),false);
assert.equal(check({fields:[{type:'hidden',value:'token',defaultValue:''}]}),true);
assert.equal(check({fields:[{tagName:'OPTION',selected:true,defaultSelected:false,closest:()=>({selectedIndex:1})}]}),false);
console.log("11 tab discard checks passed");
