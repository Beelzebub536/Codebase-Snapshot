#!/bin/bash

echo "# not a comment"
cat <<END
# heredoc line, not a comment
END
x=1
