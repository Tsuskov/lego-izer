// Handgeschriebener WebGL-Renderer: Bricks als Boxen mit Noppen,
// Orbit-Kamera, Schicht-Cutoff über Uniform. Keine Bibliotheken.
"use strict";

const LegoGL = (() => {
  let gl, prog, buf, nVerts = 0, canvas;
  let loc = {};
  let yaw = 0.9, pitch = 0.55, dist = 60, center = [0, 0, 0];
  let maxLayer = 1000;
  let drawPending = false;

  const VS = `
    attribute vec3 aPos; attribute vec3 aNrm; attribute vec3 aCol; attribute float aLayer;
    uniform mat4 uMVP;
    varying vec3 vCol; varying float vLayer;
    void main() {
      float d = max(dot(normalize(aNrm), normalize(vec3(0.4, 0.25, 0.88))), 0.0);
      vCol = aCol * (0.5 + 0.55 * d);
      vLayer = aLayer;
      gl_Position = uMVP * vec4(aPos, 1.0);
    }`;
  const FS = `
    precision mediump float;
    varying vec3 vCol; varying float vLayer;
    uniform float uMaxLayer;
    void main() {
      if (vLayer > uMaxLayer + 0.5) discard;
      gl_FragColor = vec4(vCol, 1.0);
    }`;

  function shader(type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS))
      throw new Error(gl.getShaderInfoLog(s));
    return s;
  }

  // --- 4x4-Matrizen, column-major wie WebGL sie erwartet ---
  function perspective(fovy, aspect, near, far) {
    const f = 1 / Math.tan(fovy / 2), nf = 1 / (near - far);
    return [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) * nf, -1, 0, 0, 2 * far * near * nf, 0];
  }
  function normalize(v) {
    const l = Math.hypot(v[0], v[1], v[2]) || 1;
    return [v[0] / l, v[1] / l, v[2] / l];
  }
  function cross(a, b) {
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  }
  function lookAt(eye, at, up) {
    const z = normalize([eye[0] - at[0], eye[1] - at[1], eye[2] - at[2]]);
    const x = normalize(cross(up, z));
    const y = cross(z, x);
    return [
      x[0], y[0], z[0], 0,
      x[1], y[1], z[1], 0,
      x[2], y[2], z[2], 0,
      -(x[0] * eye[0] + x[1] * eye[1] + x[2] * eye[2]),
      -(y[0] * eye[0] + y[1] * eye[1] + y[2] * eye[2]),
      -(z[0] * eye[0] + z[1] * eye[1] + z[2] * eye[2]), 1,
    ];
  }
  function mul(a, b) {
    const o = new Array(16);
    for (let c = 0; c < 4; c++)
      for (let r = 0; r < 4; r++)
        o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
    return o;
  }

  function draw() {
    drawPending = false;
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.round(canvas.clientWidth * dpr));
    const h = Math.max(1, Math.round(canvas.clientHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    gl.viewport(0, 0, w, h);
    gl.clearColor(0.078, 0.086, 0.102, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    if (!nVerts) return;

    const cp = Math.cos(pitch);
    const eye = [
      center[0] + dist * cp * Math.cos(yaw),
      center[1] + dist * cp * Math.sin(yaw),
      center[2] + dist * Math.sin(pitch),
    ];
    const mvp = mul(perspective(0.9, w / h, 0.5, dist * 10 + 100), lookAt(eye, center, [0, 0, 1]));
    gl.uniformMatrix4fv(loc.uMVP, false, mvp);
    gl.uniform1f(loc.uMaxLayer, maxLayer);
    gl.drawArrays(gl.TRIANGLES, 0, nVerts);
  }

  function requestDraw() {
    if (!drawPending) {
      drawPending = true;
      requestAnimationFrame(draw);
    }
  }

  function init(c) {
    canvas = c;
    gl = canvas.getContext("webgl", { antialias: true });
    if (!gl) throw new Error("WebGL nicht verfügbar");
    prog = gl.createProgram();
    gl.attachShader(prog, shader(gl.VERTEX_SHADER, VS));
    gl.attachShader(prog, shader(gl.FRAGMENT_SHADER, FS));
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS))
      throw new Error(gl.getProgramInfoLog(prog));
    gl.useProgram(prog);
    gl.enable(gl.DEPTH_TEST);

    buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    const stride = 40; // 10 floats: pos3 nrm3 col3 layer1
    for (const [name, size, off] of [["aPos", 3, 0], ["aNrm", 3, 12], ["aCol", 3, 24], ["aLayer", 1, 36]]) {
      const a = gl.getAttribLocation(prog, name);
      gl.enableVertexAttribArray(a);
      gl.vertexAttribPointer(a, size, gl.FLOAT, false, stride, off);
    }
    loc.uMVP = gl.getUniformLocation(prog, "uMVP");
    loc.uMaxLayer = gl.getUniformLocation(prog, "uMaxLayer");

    // Orbit: Maus, Touch, Rad
    let drag = null, pinch = 0;
    canvas.addEventListener("pointerdown", (e) => {
      drag = [e.clientX, e.clientY];
      canvas.setPointerCapture(e.pointerId);
    });
    canvas.addEventListener("pointermove", (e) => {
      if (!drag) return;
      yaw -= (e.clientX - drag[0]) * 0.008;
      pitch = Math.min(1.5, Math.max(-1.5, pitch + (e.clientY - drag[1]) * 0.008));
      drag = [e.clientX, e.clientY];
      requestDraw();
    });
    canvas.addEventListener("pointerup", () => (drag = null));
    canvas.addEventListener("wheel", (e) => {
      e.preventDefault();
      dist *= Math.exp(e.deltaY * 0.0012);
      requestDraw();
    }, { passive: false });
    canvas.addEventListener("touchmove", (e) => {
      if (e.touches.length === 2) {
        e.preventDefault();
        const d = Math.hypot(
          e.touches[0].clientX - e.touches[1].clientX,
          e.touches[0].clientY - e.touches[1].clientY,
        );
        if (pinch) dist *= pinch / d;
        pinch = d;
        requestDraw();
      }
    }, { passive: false });
    canvas.addEventListener("touchend", () => (pinch = 0));
    window.addEventListener("resize", requestDraw);
    requestDraw();
  }

  // --- Geometrie ---
  function pushQuad(v, p0, p1, p2, p3, n, col, layer) {
    for (const p of [p0, p1, p2, p0, p2, p3])
      v.push(p[0], p[1], p[2], n[0], n[1], n[2], col[0], col[1], col[2], layer);
  }

  function addBox(v, x0, y0, z0, x1, y1, z1, col, layer) {
    pushQuad(v, [x0, y0, z0], [x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [-1, 0, 0], col, layer);
    pushQuad(v, [x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1], [1, 0, 0], col, layer);
    pushQuad(v, [x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1], [0, -1, 0], col, layer);
    pushQuad(v, [x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1], [0, 1, 0], col, layer);
    pushQuad(v, [x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [0, 0, -1], col, layer);
    pushQuad(v, [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1], [0, 0, 1], col, layer);
  }

  function addStud(v, cx, cy, zb, col, layer) {
    const r = 0.3, zt = zb + 0.21, seg = 8;
    for (let i = 0; i < seg; i++) {
      const a0 = (i / seg) * 2 * Math.PI, a1 = ((i + 1) / seg) * 2 * Math.PI, am = (a0 + a1) / 2;
      const p00 = [cx + r * Math.cos(a0), cy + r * Math.sin(a0), zb];
      const p10 = [cx + r * Math.cos(a1), cy + r * Math.sin(a1), zb];
      const p11 = [p10[0], p10[1], zt];
      const p01 = [p00[0], p00[1], zt];
      pushQuad(v, p00, p10, p11, p01, [Math.cos(am), Math.sin(am), 0], col, layer);
      v.push(
        cx, cy, zt, 0, 0, 1, col[0], col[1], col[2], layer,
        p01[0], p01[1], zt, 0, 0, 1, col[0], col[1], col[2], layer,
        p11[0], p11[1], zt, 0, 0, 1, col[0], col[1], col[2], layer,
      );
    }
  }

  const ZH = 1.2; // Steinhöhe in Noppeneinheiten

  // bricks: {layer,x,y,w,l,color}; colorOf(brick) -> [r,g,b] 0..1
  function setModel(bricks, nx, ny, nz, colorOf) {
    const occupied = new Set();
    for (const b of bricks)
      for (let j = 0; j < b.l; j++)
        for (let i = 0; i < b.w; i++)
          occupied.add(`${b.x + i},${b.y + j},${b.layer}`);

    const v = [];
    for (const b of bricks) {
      const col = colorOf(b);
      const z0 = b.layer * ZH + 0.02, z1 = (b.layer + 1) * ZH - 0.03;
      addBox(v, b.x + 0.05, b.y + 0.05, z0, b.x + b.w - 0.05, b.y + b.l - 0.05, z1, col, b.layer);
      for (let j = 0; j < b.l; j++)
        for (let i = 0; i < b.w; i++)
          if (!occupied.has(`${b.x + i},${b.y + j},${b.layer + 1}`))
            addStud(v, b.x + i + 0.5, b.y + j + 0.5, z1, col, b.layer);
    }

    const data = new Float32Array(v);
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
    nVerts = data.length / 10;

    center = [nx / 2, ny / 2, (nz * ZH) / 2];
    dist = Math.max(nx, ny, nz * ZH) * 1.9;
    maxLayer = nz;
    requestDraw();
  }

  function setMaxLayer(k) {
    maxLayer = k;
    requestDraw();
  }

  return { init, setModel, setMaxLayer };
})();
