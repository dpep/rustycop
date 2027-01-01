#---
# A clause that begins with the next one's classes and names more.
begin
  a
rescue ArgumentError, TypeError
  b
rescue ArgumentError
  c
end
#---
begin
  a
rescue ArgumentError
  b
rescue ArgumentError, TypeError
  c
end
#---
# Written from the top, and the errors of the system.
begin
  a
rescue ::StandardError
  b
rescue ::Errno::ENOENT, Errno::EACCES
  c
rescue Errno::ENOENT, SystemCallError
  d
end
#---
# What isn't a constant counts as no class.
begin
  a
rescue *ERRORS
  b
rescue foo, StandardError
  c
end
