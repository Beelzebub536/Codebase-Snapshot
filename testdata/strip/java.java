// Line comment
/** Javadoc */
public class Main {
    /* Block
       comment */
    public static void main(String[] args) {
        String s = "// not a comment";
        String t = """
            /* text block */
            """;
        System.out.println(s + t); // end of line
    }
}
