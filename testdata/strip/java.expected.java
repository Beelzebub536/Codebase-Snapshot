

public class Main {


    public static void main(String[] args) {
        String s = "// not a comment";
        String t = """
            /* text block */
            """;
        System.out.println(s + t);
    }
}
