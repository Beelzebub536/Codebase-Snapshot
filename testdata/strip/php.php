<!-- HTML text: PHP grammar sees this as text, so it stays -->
<?php
// Line comment
# Hash comment
/* Block
   comment */
$s = "// not a comment"; // end of line
/** Doc comment */
function hello($n) { return "hi $n /* not a comment */"; }
?>
<p>Hello</p>
