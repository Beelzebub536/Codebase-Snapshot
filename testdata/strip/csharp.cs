// Line comment
/// <summary>Doc comment</summary>
public class Program
{
    /* Block
       comment */
    public static void Main()
    {
        var s = "// not a comment";
        var v = @"/* verbatim */";
        System.Console.WriteLine(s + v); // end of line
    }
}
