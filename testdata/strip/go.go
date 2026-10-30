// Package comment
package main

import "fmt" // end of line

/* Block
   comment */
func main() {
	s := "// not a comment"
	r := `/* raw string */`
	fmt.Println(s, r)
}
