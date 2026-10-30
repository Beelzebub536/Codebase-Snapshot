// Line comment
/* Block comment
   spanning lines */
const url = "http://example.com/*not a comment*/"; // end of line
const re = /\/\/ not a comment/g;
const tpl = `template // not a comment ${url}`;
/** Doc comment */
function add(a, b) {
  return a /* inline */ + b;
}
