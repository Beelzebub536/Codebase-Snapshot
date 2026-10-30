


const url = "http://example.com/*not a comment*/";
const re = /\/\/ not a comment/g;
const tpl = `template // not a comment ${url}`;

function add(a, b) {
  return a  + b;
}
