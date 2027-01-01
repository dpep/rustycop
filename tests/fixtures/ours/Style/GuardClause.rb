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
