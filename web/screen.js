// Puts the 320x180 framebuffer on screen through a small CRT shader.
const VERT = 'attribute vec2 p;varying vec2 v;void main(){v=p*.5+.5;gl_Position=vec4(p,0.,1.);}';
const FRAG = `precision highp float;
varying vec2 v;uniform sampler2D t;uniform vec2 res;uniform float crt;
vec3 px(vec2 u){return texture2D(t,vec2(u.x,1.-u.y)).rgb;}
// Sharp pixels at any scale: blend only across the texel edge.
vec3 crisp(vec2 u){vec2 s=vec2(320.,180.);vec2 a=u*s-.5,i=floor(a),f=a-i;
 vec2 w=clamp(s/res,0.,1.);return px((i+.5+smoothstep(.5-w*.5,.5+w*.5,f))/s);}
void main(){
 vec2 c=v*2.-1.;
 vec2 b=c*(1.+crt*vec2(.018,.026)*c.yx*c.yx);
 vec2 u=b*.5+.5;
 if(u.x<0.||u.y<0.||u.x>1.||u.y>1.){gl_FragColor=vec4(0.,0.,0.,1.);return;}
 vec3 col=crisp(u);
 if(crt>.5){
  vec2 o=vec2(1.3/320.,1.3/180.);
  vec3 glow=(px(u+vec2(o.x,0.))+px(u-vec2(o.x,0.))+px(u+vec2(0.,o.y))+px(u-vec2(0.,o.y))
   +px(u+o)+px(u-o)+px(u+vec2(o.x,-o.y))+px(u+vec2(-o.x,o.y)))/8.;
  float line=.5+.5*cos(6.28318*(u.y*180.));
  float k=smoothstep(2.,3.5,res.y/180.);
  col=mix(col,col*(1.-.20*(1.-line)),k)+glow*glow*.22;
  col*=1.03-.22*dot(c,c)*.5;
 }
 gl_FragColor=vec4(col,1.);
}`;

export function makeScreen(canvas) {
  let crt = true;
  const gl = canvas.getContext('webgl', { alpha: false, antialias: false });
  const size = () => {
    const r = canvas.getBoundingClientRect();
    const d = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(320, Math.round(r.width * d));
    const h = Math.max(180, Math.round(r.height * d));
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
  };
  if (!gl) {
    const small = Object.assign(document.createElement('canvas'), { width: 320, height: 180 });
    const sg = small.getContext('2d');
    const g = canvas.getContext('2d');
    return {
      setCrt: () => {},
      draw(bytes) {
        size();
        sg.putImageData(new ImageData(new Uint8ClampedArray(bytes), 320, 180), 0, 0);
        g.imageSmoothingEnabled = false;
        g.drawImage(small, 0, 0, canvas.width, canvas.height);
      },
    };
  }
  const prog = gl.createProgram();
  for (const [type, src] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, FRAG]]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(s));
    gl.attachShader(prog, s);
  }
  gl.linkProgram(prog);
  gl.useProgram(prog);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const at = gl.getAttribLocation(prog, 'p');
  gl.enableVertexAttribArray(at);
  gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  for (const [k, x] of [
    [gl.TEXTURE_MIN_FILTER, gl.LINEAR],
    [gl.TEXTURE_MAG_FILTER, gl.LINEAR],
    [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
    [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
  ]) gl.texParameteri(gl.TEXTURE_2D, k, x);
  const uRes = gl.getUniformLocation(prog, 'res');
  const uCrt = gl.getUniformLocation(prog, 'crt');
  return {
    setCrt: (on) => (crt = on),
    draw(bytes) {
      size();
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 320, 180, 0, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
      gl.uniform2f(uRes, canvas.width, canvas.height);
      gl.uniform1f(uCrt, crt ? 1 : 0);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
  };
}
