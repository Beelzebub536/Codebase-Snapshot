<!-- HTML text: PHP grammar sees this as text, so it stays -->
<?php




$s = "// not a comment";

function hello($n) { return "hi $n /* not a comment */"; }
?>
<p>Hello</p>
