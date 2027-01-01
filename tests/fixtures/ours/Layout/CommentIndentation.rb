#---
def é
    # é
  'é' # a
      # b
  # c
     # d
     # e

     # f
  if a
  # g
    b
      # h
    # i
  else
  # j
    # k
    c
  # l
  end
# m
  end_é
# n
  [
   # o
  ]
 # p
  endless
end

  # q

   # r
#---
'é' + # é
      # b
  'c'
é # a
  # é

é(1, # é
     # ü
  2)
  # v
when_é = 1
  # v
elsé = 1
  # w
#--- {"config":{"AllowForAlignment":true}}
é = 1 # a
      # b
     # c
      # d
é = 1
      # e
#--- {"others":{"Layout/AccessModifierIndentation":{"EnforcedStyle":"outdent"}, "Layout/IndentationWidth":{"Width":4}}}
class A
# a
private # é
# b
protected é
    # c
public
  # d
end
#--- {"others":{"Layout/IndentationStyle":{"EnforcedStyle":"tabs"}}}
def é
# a
	1
end
#--- {"source":"def a\n\t# é\n  1\n \t # b\n  # c\n\t2\nend\n"}
#--- {"why":"an interpolated comment is inside a string"}
<<~A
  a #{
# é
    b
      # c
  }
A
#--- {"source":"a\n  # é\n__END__\n  b\n"}
#---
  # a
=begin
 é
=end
  # b
a
#---
class A
    # é
  private

  # é
end
#--- {"why": "Without a token before it, `__END__` ends nothing.", "source": " # a\n__END__\nputs 1\n"}
#--- {"why": "A carriage return left of `\\r\\r\\n` is not in the line, and counts for what comes after.", "source": "  # a\r\r\n\r\r\nputs 1\n"}
