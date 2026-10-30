// Line comment
/// Doc comment
#include <string>

/* Block
   comment */
int main() {
    std::string s = "// not a comment";
    auto raw = R"(/* raw string */)";
    return static_cast<int>(s.size() + raw[0]); // end of line
}
