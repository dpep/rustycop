#--- {"config":{"DefLikeMacros":["foo","bar"]}}
foo :a do
end
bar :b do
end
baz :c do
end
baz :d do
end
self.foo :e do
end
self.foo :f do
end
foo :g
foo :h
x.foo :i do
end
foo { a }
-> { b }
x = foo do
end
foo do
end
#--- {"source":"class A\n  def a; end\n  def b; end\n\n  def c\n  end\n\n\n  def d\n  end\n  # e\n  def e\n  end\n\n  # f\n\n  def f\n  end\n   \t\n  def g\n  end\n\n\n  # h\n  def h\n  end; def i\n  end\n  def self.j() = 1\n  def k() = 2\n  def l() =\n    3\n  def m\n    1; end\n  def n(\n    a); end\n  def o\n    1 end\nend\n"}
#--- {"source":"def a\nend\n\f\u000b\ndef b\nend\n\f\n\u000b\ndef c\nend\n"}
#--- {"config":{"NumberOfEmptyLines":[1,2],"AllowAdjacentOneLineDefs":false}}
def a
end
def b; end
def c; end



def d
end


def e
end
class F
end
class G
end
module H; end
module I; end
if x
  def j
  end
  def k
  end
end
(def l
end
def m
end)
foo(def n
end, def o
end)
#---
def a = <<~A
  b
A
def b = 1
def c = foo(<<~A, 1)
  b
A

def d = 1
def e
  <<~A; end
  b
A
def f; end
def g(a = <<~A) = 1
  b
A
# c

# d
def h = 1
# e

def i = 1

# f
def j = 1
