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
#---
# RuboCop doesn't load the project, so its classes count as none.
begin
  a
rescue Foo::Error, Foo::Other
  b
rescue StandardError
  c
rescue Bar
  d
end
#---
begin
  a
rescue StandardError, Foo::Error
  b
rescue ArgumentError
  c
end
#---
# What RuboCop has loaded of Ruby's library makes no difference here.
begin
  a
rescue JSON::ParserError, EncodingError
  b
rescue IO::WaitReadable
  c
rescue Timeout::Error
  d
rescue EOFError, URI::InvalidURIError
  e
end
#---
begin
  a
rescue Timeout::Error
  b
rescue TypeError
  c
rescue StandardError
  d
rescue KeyError
  e
end
