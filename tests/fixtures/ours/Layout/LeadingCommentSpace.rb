#--- {"source": "#!/a\n#!b\n#é\n#!c\n##d\n#=e\n#\n###\n#+ f\n#++\n#--a\n#　g\n# h\n#:i\n#[j]\n#|k\n#*l\n#-\n#ruby=m\n#$n\n=begin\n#o\n=end\n#\\p\n"}
#--- {"config": {"AllowDoxygenCommentStyle": true, "AllowGemfileRubyComment": true, "AllowRBSInlineAnnotation": true, "AllowSteepAnnotation": true, "AllowYARDCommentBlockSeparator": true}, "source": "a #:b\r\n#[c]\r\n#[]\r\n#[\r\n#|d\r\n#*\r\n#**e\r\n#-\r\n#-- \r\n#-f\r\n#ruby=m\r\n#$n\r\n#@o\r\n#-\t \r\n"}
#--- {"source": "a\n#!b\n__END__\n#c\n"}
#--- {"source": "#\\ -w\n#!a\n"}
