#--- {"why":"A condition that ends with a block is on one line if the braces are."}
def é
  if a(1,
       2) { é }
    b
    c
    d
  end
end
def é
  if a { é
  }
    b
    c
    d
  end
end
#--- {"others":{"Layout/LineLength":{"Max":80}}}
if something_that_makes_the_guard_clause_too_long_to_fit_on_one_line
  raise "the message"
else
end
