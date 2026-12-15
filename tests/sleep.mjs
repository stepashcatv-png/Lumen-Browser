// Exercise the exact guard embedded in Lumen with a minimal document fixture.
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import assert from 'node:assert/strict';
const source = readFileSync(new URL('../src/can_sleep.js', import.meta.url), 'utf8');
function check({ edited=false, fields=[], media=[], readyState='complete', pictureInPictureElement=null, activeElement=null }={}) {
  return runInNewContext(source, {
    window: { __lumenHasEdits: () => edited },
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
const init = readFileSync(new URL('../src/input_guard.js', import.meta.url), 'utf8');
const handlers = {};
const radio = {type:'radio',checked:true,defaultChecked:false};
const formRadio = {...radio,form:{}};
const page = {
  window: { addEventListener: (event,fn) => { handlers[event]=fn; } },
  document: {readyState:'complete', querySelectorAll: selector => selector === "audio,video" ? [] : [radio,formRadio]},
};
runInNewContext(init,page);
assert.equal(runInNewContext(source,{...page,window:{}}),false);
assert.equal(runInNewContext(source,page),false);
formRadio.checked=false;
assert.equal(runInNewContext(source,page),true);
handlers.input({isTrusted:false});
assert.equal(runInNewContext(source,page),true);
handlers.change({isTrusted:true});
assert.equal(runInNewContext(source,page),false);
console.log("16 tab discard checks passed");
