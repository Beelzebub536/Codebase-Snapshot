



def greet(name)
  s = "# not a comment"
  text = <<~TEXT
    # heredoc, not a comment
  TEXT
  "#{s} #{name} #{text}"
end
