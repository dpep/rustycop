#--- {"config": {"Max": 1}}
def a
  b
end

def a
  b
  c
end

def a
  b

  # comment
end

def a
  # comment
  b
  # comment
  #
  c
end

def self.a
  b
  c
end

def a; end

def a
end

def a = [
  1,
]

def a() = 1

define_method(:a) do
  b
  c
end

define_method("a") { b }

foo.define_method(x) do
  b
  c
end

define_method do
  b
  c
end

define(:a) do
  b
  c
end
#--- {"config": {"Max": 1, "CountComments": true}}
def a
  b
  # comment
end

def a

  b

end
#--- {"config": {"Max": 2}}
# Heredocs: the text counts, also below the last line of the method.
def a
  b(<<~X)
    c
    # d

  X
end

def a = <<~X
  b
  c
  d
X

def a = b(<<~X)
  b
  c
  d
X

def a = b(<<~X, <<~Y)
  b
X
  c
  d
Y

def a = b(<<~`X`)
  b
  c
  d
X

def a
  if b
    c(<<~X)
      d
    X
  end
end

def a
  <<~X
    b
    c
  X
end
#--- {"config": {"Max": 1, "CountAsOne": ["array", "hash", "heredoc", "method_call"]}}
def a
  [
    1,
    2
  ]
end

def a
  b = {
    c: 1,
    d: 2
  }
end

def a
  b = <<~X
    c
    d
  X
end

def a
  b(
    1,
    2
  )
end

def a
  b&.c(
    1,
    2
  )
end

def a
  b = [
    1,
    {
      c: 1
    }
  ]
  d
end

def a
  x = "b
  c
  d"
end
#--- {"config": {"Max": 1, "CountAsOne": ["hash"]}}
def a
  b(
    c: 1,
    d: 2
  )
end

def a
  b(c: 1,
    d: 2)
end

def a
  b(
    1,
    c: 1,
    d: 2
  )
end

def a
  b c: 1,
    d: 2
end

def a
  super(
    c: 1,
    d: 2
  )
end

def a
  b({
    c: 1,
    d: 2
  })
end
#--- {"config": {"Max": 1, "AllowedMethods": ["a", "b"], "AllowedPatterns": ["^c"]}}
def a
  1
  2
end

def cc
  1
  2
end

def d
  1
  2
end

define_method(:b) do
  1
  2
end

define_method(:d) do
  1
  2
end
#--- {"config": {"Max": 2}}
# First and last lines with other code on them.
def a; b
  # c
  d; end

def a; b
  c
  d; end

def a
  "b
# c
  "
end
#--- {"why": "A limit may be written with a fraction.", "config": {"Max": 1.5}, "source": "def a\n  b\n  c\nend\n"}
