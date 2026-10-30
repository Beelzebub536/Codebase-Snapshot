#!/bin/bash
# Line comment
echo "# not a comment" # end of line
cat <<END
# heredoc line, not a comment
END
x=1 # trailing
