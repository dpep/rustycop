#--- {"source": "defined?(A) && defined?(A::B) && defined?(A::B::C)\n"}
#--- {"source": "defined?(A::B)&&defined?(A)\n"}
#--- {"source": "defined?(A) and # a\n  defined?(A::B)\n"}
#--- {"source": "defined? A and defined? A::B\n"}
#--- {"source": "defined?(a) && defined?(a.b) && c\n"}
#--- {"source": "defined?(a.b) && defined?(a&.b.c)\n"}
#--- {"source": "defined?(A) && (defined?(A::B) && c)\n"}
#--- {"source": "(defined?(A) && defined?(A::B)) || c\n"}
#--- {"source": "defined?(A) && defined?(A)\ndefined?(A::B) && defined?(A) && defined?(A)\n"}
#--- {"source": "defined?(::A) && defined?(::A::B)\ndefined?(A) && defined?(::A::B)\n"}
#--- {"source": "defined?(a) && defined?(a && b) && defined?(a.c)\n"}
#--- {"source": "defined?(@a) && defined?(@a.b)\n"}
#--- {"source": "é = defined?(A::B)  &&  defined?(A)   && 1\né = defined?(A)  &&  defined?(A::B)   ;  1\n"}
#--- {"source": "defined?(A) &&\n  # and\n  defined?(A::B)\n"}
#--- {"source": "defined?(A::B) # and\n  .a && defined?(A)\n"}
