#---
raise Exception.new, a
raise Exception.new("b"), cause: c
raise Exception.new("b")
raise Exception, a
