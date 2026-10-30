


interface User {
  name: string;
}
const s: string = "// not a comment";

export function hello(u: User): string {
  return `hi ${u.name} /* not a comment */ ${s}`;
}
