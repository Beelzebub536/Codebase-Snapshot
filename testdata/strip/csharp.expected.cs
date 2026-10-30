

public class Program
{


    public static void Main()
    {
        var s = "// not a comment";
        var v = @"/* verbatim */";
        System.Console.WriteLine(s + v);
    }
}
