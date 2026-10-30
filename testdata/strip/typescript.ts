// Line comment
/* Block
   comment */
interface User {
  name: string; // end of line
}
const s: string = "// not a comment";
/** Doc comment */
export function hello(u: User): string {
  return `hi ${u.name} /* not a comment */ ${s}`;
}
