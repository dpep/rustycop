#--- {"source": "+\"#{a}\""}
#--- {"source": "\"#{a}\".dup"}
#--- {"source": "\"#{a}\"&.dup"}
#--- {"source": "String.new(\"#{a}\")"}
#--- {"source": "::String.new(\"#{a}\")"}
#--- {"source": "A::String.new(\"#{a}\")"}
#--- {"source": "String.new(\"#{a}\", b)"}
#--- {"source": "String.new \"#{a}\""}
#--- {"source": "\"#{a}\".dup(1)"}
#--- {"source": "\"#{a}\".+@"}
#--- {"source": "-\"#{a}\""}
#--- {"source": "+\"a\""}
#--- {"source": "\"a\" \"b\".dup"}
#--- {"source": "+\"#@a\""}
#--- {"source": "+\"#$a\""}
#--- {"source": "+\"#@@a\""}
#--- {"source": "+\"#$1\""}
#--- {"source": "\"#{}\".dup"}
#--- {"source": "<<~A.dup\n  #{b}\nA"}
#--- {"source": "<<~A.dup\n  b\n  c\nA"}
#--- {"source": "<<~A.dup\n  #$1\nA"}
#--- {"source": "String.new(<<~A)\n  #{b}\nA"}
#--- {"source": "String.new( # a\n  \"#{b}\"\n)"}
#--- {"source": "\"#{a}\" # b\n  .dup"}
#--- {"source": "\"#{a # b\n}\".dup"}
#--- {"source": "\"#{a}\" \\\n  \"b\".dup"}
#--- {"source": "(\"#{a}\").dup"}
#--- {"source": "\"#{a}\".clone"}
#--- {"source": "%(#{a}).dup.b"}
#--- {"source": "+\"a#{+\"#{b}\"}\""}
#--- {"source": "`#{a}`.dup"}
#--- {"source": "String.new(<<~A # b\n  #{c}\nA\n)"}
