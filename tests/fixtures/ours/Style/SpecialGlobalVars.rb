#---
Kernel.require 'English'
puts $!
#---
puts $!
Kernel.require 'English'
puts $?
#---
puts $*
puts "#{$:} #$! #{$LOAD_PATH}"
#---
foo.require 'English'
puts (($!))
