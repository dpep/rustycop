#---
def a(_b, *_d, _c: 1, &_e)
  _b + _c + _d + _e
end

def a(_b)
  1
end

def a(_b)
  super
end

def a(_b)
  binding
end

a { |_b, _c: 1| _b + _c }
_f = 1
_f
_g = 1
_ = 1
_
h = 1
h
#--- {"config": {"AllowKeywordBlockArguments": true}}
def a(_c: 1)
  _c
end
a { |_b, _c: 1, _d:| _b + _c + _d }
