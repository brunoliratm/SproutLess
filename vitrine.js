// The page and its optional rendering worker use the same game packages.
const renderWorker = typeof document === 'undefined';
const stageURL = renderWorker ? null : document.currentScript.src;
const motorURL = 'media/Elenco/motor.js?v=41926cd2dc6b';
let motorBytes;

function sproutData(encoded) {
  const bytes = typeof Uint8Array.fromBase64 === 'function'
    ? Uint8Array.fromBase64(encoded)
    : Uint8Array.from(atob(encoded), c => c.charCodeAt(0));
  if (renderWorker) motorBytes = bytes;
  else document.currentScript.bytes = bytes;
}

function readPackage(src) {
  return new Promise((resolve, reject) => {
    const script = document.createElement('script');
    script.src = new URL(src, stageURL);
    script.onload = script.onerror = () => {
      script.remove();
      if (script.bytes) resolve(script.bytes);
      else reject(new Error('Não foi possível abrir '+src));
    };
    document.head.append(script);
  });
}

async function loadEngine() {
  if (!motorBytes) {
    if (renderWorker) importScripts(motorURL);
    else motorBytes = await readPackage(motorURL);
  }
  await sproutViewer({module_or_path:motorBytes});
  motorBytes = null;
}

// One animation clock for both paths. Only send changes of pose to the page.
function actorRenderer(canvas, notify) {
  let context, viewer, active, selected, pose, visible = false;
  let raf, nextPose, last, time = 0, age = -1, turn = 0, target = 0;
  let engine, sequence = 0;
  function stop() {
    ++sequence;
    cancelAnimationFrame(raf);
    clearTimeout(nextPose);
    last = undefined;
  }
  function reset() {
    viewer?.free();
    viewer = active = pose = null;
  }
  function initViewer() {
    context ??= canvas.getContext('webgl2', {alpha:true, antialias:true, failIfMajorPerformanceCaveat:true});
    if (!context) throw new Error('WebGL 2');
    viewer ??= new sproutViewer.Vitrine(context);
  }
  function frame(now) {
    const elapsed = last === undefined ? 0 : (now - last) / 1000;
    if (last === undefined || elapsed >= 0.031) {
      last = now;
      // Only the cloth and foliage physics need a bounded timestep.
      const dt = Math.min(elapsed, 0.1);
      time += dt;
      if (age >= 0) age += elapsed;
      turn += (target - turn) * (1 - Math.exp(-7 * dt));
      let surge = age >= 0.85 && age < 3.4;
      if (viewer && active === selected.id) {
        try {
          const amount = selected.reduced
            ? viewer.frame(0, 0, surge ? 1.5 : -1, 0)
            : viewer.frame(time, dt, age, turn);
          surge = amount > 0.05;
        } catch {
          if (renderWorker) return notify({retry:true});
          reset();
        }
      }
      if (pose !== surge) {
        pose = surge;
        notify({key:selected.key, live:active === selected.id, surge});
      }
      if (age >= 3.4) age = -1;
    }
    if (selected.reduced && age >= 0) {
      // With reduced motion the still changes only twice during a Surge.
      const untilChange = (age < 0.85 ? 0.85 : 3.4) - age;
      nextPose = setTimeout(() => { raf = requestAnimationFrame(frame); }, untilChange * 1000);
    } else if (age >= 0 || (active === selected.id && !selected.reduced)) {
      raf = requestAnimationFrame(frame);
    }
  }
  async function play() {
    stop();
    if (!visible || !selected) return;
    const ticket = sequence;
    pose = null;
    if (active !== selected.id && selected.bytes && !context?.isContextLost()) {
      try {
        const ready = await engine;
        if (ticket !== sequence) return;
        if (!ready) { engine = null; throw new Error('WebAssembly'); }
        initViewer();
        viewer.select(selected.bytes);
        active = selected.id;
      } catch {
        if (renderWorker) return notify({retry:true});
        reset();
      }
    }
    raf = requestAnimationFrame(frame);
  }
  canvas.addEventListener('webglcontextlost', event => {
    event.preventDefault();
    stop();
    reset();
    if (selected) notify({key:selected.key, live:false, surge:false});
    if (visible && selected) raf = requestAnimationFrame(frame);
  });
  canvas.addEventListener('webglcontextrestored', play);
  return message => {
    if ('target' in message) { target = message.target; return; }
    if (message.pause) { visible = false; stop(); return; }
    if (!engine) {
      engine = loadEngine().then(() => {
        // Compile shaders in parallel with the first character download.
        if (renderWorker) initViewer();
        return true;
      }).catch(() => false);
    }
    if (message.warm) return;
    if (message.key !== selected?.key) age = message.transform ? 0 : -1;
    selected = message;
    visible = true;
    play();
  };
}

if (renderWorker) {
  self.onunhandledrejection = event => {
    event.preventDefault();
    self.postMessage({retry:true});
  };
  self.onmessage = ({data}) => {
    if (!self.requestAnimationFrame || !self.cancelAnimationFrame) return self.postMessage({retry:true});
    const render = actorRenderer(data.canvas, state => self.postMessage(state));
    self.onmessage = ({data}) => render(data);
    render({warm:true});
  };
}

function characterStage(model, introReady) {
  let canvas = model.querySelector('canvas');
  let worker, send, selected, visible = false, key = 0, attempt = 0;
  let switchTimer, warmTimer, lastSelection = -Infinity;
  const models = new Map();
  const pending = new Map();
  function update(state) {
    if (state.key !== key) return;
    model.classList.toggle('live', state.live);
    model.classList.toggle('surging', state.surge);
  }
  function usePage() {
    if (send && !worker) return;
    if (worker) {
      worker.onmessage = worker.onerror = null;
      worker.terminate();
    }
    worker = null;
    model.classList.remove('live');
    // A transferred canvas cannot be reclaimed by the document.
    const replacement = canvas.cloneNode(false);
    canvas.replaceWith(replacement);
    canvas = replacement;
    send = actorRenderer(canvas, update);
    if (visible) play();
  }
  function prepare() {
    if (send) return;
    if (location.protocol !== 'file:' && window.Worker && canvas.transferControlToOffscreen) {
      try {
        worker = new Worker(stageURL);
        worker.onmessage = ({data}) => { if (data.retry) usePage(); else update(data); };
        worker.onerror = event => { event.preventDefault(); usePage(); };
        const surface = canvas.transferControlToOffscreen();
        worker.postMessage({canvas:surface}, [surface]);
        send = message => worker.postMessage(message);
        return;
      } catch {
        usePage();
        return;
      }
    }
    send = actorRenderer(canvas, update);
    send({warm:true});
  }

  // Reuse pending requests and the last four compressed models, not GPU meshes.
  async function load(id) {
    if (pending.has(id)) return pending.get(id);
    let bytes = models.get(id);
    if (!bytes) {
      const promise = readPackage(actorFiles[id]).catch(() => null);
      pending.set(id, promise);
      bytes = await promise;
      pending.delete(id);
      if (!bytes) return null;
    }
    models.delete(id);
    models.set(id, bytes);
    if (models.size > 4) models.delete(models.keys().next().value);
    return bytes;
  }
  async function play() {
    const ticket = ++attempt;
    clearTimeout(switchTimer);
    if (!visible || !selected) { send?.({pause:true}); return; }
    const request = selected;
    prepare();
    if (!request.transform) await introReady;
    if (ticket !== attempt || request !== selected) return;
    const bytes = await load(request.id);
    if (ticket === attempt && request === selected) send({...request, bytes, reduced:reduced.matches});
  }
  watchSection(model, near => {
    clearTimeout(warmTimer);
    if (!near || !canPrepareMedia()) return;
    warmTimer = setTimeout(() => {
      if (selected && !visible && !send && !document.hidden && !document.querySelector('dialog[open]')) load(selected.id);
    }, 1100);
  }, {rootMargin:'320px 0px'});
  watchSection(model, value => {
    if (value === visible) return;
    visible = value;
    play();
  }, {threshold:0.16});
  reduced.addEventListener('change', play);
  let pointerFrame, pointerX;
  model.parentElement.addEventListener('pointermove', e => {
    if (e.pointerType !== 'mouse' || !visible || reduced.matches || !send) return;
    pointerX = e.clientX;
    pointerFrame ??= requestAnimationFrame(() => {
      pointerFrame = null;
      const rect = model.parentElement.getBoundingClientRect();
      if (rect.width) send({target:((pointerX - rect.left) / rect.width - 0.5) * 0.85});
    });
  });
  model.parentElement.addEventListener('pointerleave', () => {
    cancelAnimationFrame(pointerFrame);
    pointerFrame = null;
    send?.({target:0});
  });
  return (id, transform) => {
    if (id !== selected?.id) model.classList.remove('live');
    selected = {id, transform, key:++key};
    send?.({pause:true});
    model.classList.remove('surging');
    model.style.setProperty('--still', 'url('+picture(id,'-surto')+')');
    // Show the caption and still immediately, skipping fleeting downloads.
    const now = performance.now();
    clearTimeout(switchTimer);
    if (visible && now - lastSelection < 140 && !models.has(id) && !pending.has(id)) {
      switchTimer = setTimeout(play, 90);
    } else play();
    lastSelection = now;
  };
}
