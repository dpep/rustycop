#---
require "a"
require "a"
require "a"
require "b"
require_relative "a"
require_relative "a"
Kernel.require "a"
::Kernel.require "b"
foo.require "a"
require
require "a", 1
require "a", 1
require a
require a
require File.join("a", b)
require File.join("a", b)
require File.join("a", c)
require_relative a
#---
require "a"
if b
  require "a"
  require "a"
end

def c
  require "a"
  require "a"; d
end

begin
  require "a"
  require "a"
end
foo { require "a" }
foo do
  require "a"
  1
  require "a"
end
