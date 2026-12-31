#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying vec2 pix;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    pix = position.xy;
    gl_Position = Projection * Model * vec4(position, 1.0);
}