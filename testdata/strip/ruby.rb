# Line comment
=begin
Block comment
=end
def greet(name)
  s = "# not a comment" # end of line
  text = <<~TEXT
    # heredoc, not a comment
  TEXT
  "#{s} #{name} #{text}"
end
