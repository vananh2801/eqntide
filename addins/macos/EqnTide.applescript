on eqnRequest(requestText)
    set tempName to do shell script "/usr/bin/mktemp -t EqnTide"
    try
        set outFile to open for access (POSIX file tempName) with write permission
        write requestText to outFile as «class utf8»
        close access outFile
        set replyText to do shell script "@COMMAND@ < " & quoted form of tempName without altering line endings
    on error errText number errNumber
        try
            close access outFile
        end try
        do shell script "/bin/rm -f " & quoted form of tempName
        error errText number errNumber
    end try
    do shell script "/bin/rm -f " & quoted form of tempName
    return replyText
end eqnRequest
