
package main

import "fmt"



func main() {
	s := "// not a comment"
	r := `/* raw string */`
	fmt.Println(s, r)
}
