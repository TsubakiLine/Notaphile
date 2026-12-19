-keep class com.notaphile.app.NotaphileActivity {
    native <methods>;
    public void requestPickImage();
    public void copyTextToClipboard(java.lang.String);
    public void pushSpeechPcmChunk(byte[]);
    public void startLiveSpeechRecognition();
    public void stopLiveSpeechRecognition();
    public void requestPickPdf();
    public void requestSaveExport(java.lang.String, boolean, byte[]);
    public void shareExportedFile(java.lang.String, java.lang.String, byte[]);
    public byte[] renderPdfPageRgba(java.lang.String, int, int, int);
    public boolean hasAudioPermission();
    public void requestAudioPermission();
}

-keep class com.google.androidgamesdk.** { *; }
