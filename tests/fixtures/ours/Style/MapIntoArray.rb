#---
def m
  dest = []
  xs.each { |x| dest << x }
  foo
  dest
end
#---
def m
  dest = []
  dest = [] if x
  xs.each { |x| dest << x }
  dest
end
#---
dest = []
foo do
  xs.each { |x| dest << x }
end
#---
dest = []
xs.each { |x| dest << x }
other
#---
other = 1
dest = [] # empty
xs.each do |x|
  dest.push(a: x)
end
other
#---
[].tap do |dest, other|
  xs.each { |x| dest << x }
end
#---
[].tap do |dest|
  xs.each { |x| dest << x }
end
#---
def initialize
  if x
    dest = []
    xs.each { |x| dest << x }
  end
end
