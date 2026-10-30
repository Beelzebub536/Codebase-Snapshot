


#include <stdio.h>

int main(void) {
    const char *s = "/* not a comment */ // nor this";
    int a =1;
    printf("%s %d\n", s, a);
    return 0;
}
