#---
def m(a:, **)
  super do |x|
    yield x
  end
end
#---
def m(a, &given)
  foo { |x| yield(x) }
  foo[1] { |x| yield(x) }
end
#---
def m
  foo { |x, y| yield(y, x) }
end
