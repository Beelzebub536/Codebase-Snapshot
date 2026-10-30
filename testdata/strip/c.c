// Line comment
/* Block comment
   spanning lines */
#include <stdio.h> /* after include */

int main(void) {
    const char *s = "/* not a comment */ // nor this";
    int a/*x*/=1; // end of line
    printf("%s %d\n", s, a);
    return 0;
}
