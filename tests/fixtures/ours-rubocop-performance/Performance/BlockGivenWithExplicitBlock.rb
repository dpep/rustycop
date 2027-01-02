#---
def a(&b)
  block_given?
  c if block_given?
  self.block_given? && Kernel.block_given?
  d { block_given? }
end
def a(&b)
  b = 1
  block_given?
end
def a(&b)
  b, c = 1, 2
  block_given?
end
def a(&b)
  b ||= 1
  block_given?
end
def a(&)
  block_given?
end
def self.a(b, &c) = block_given?
def a(&b)
  def d = block_given?
  define_method(:e) { block_given? }
end
def a(b) = block_given?
block_given?
