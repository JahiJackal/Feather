package io.github.jahijackal.feather.preview;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

// Caller serializes all operations on the login worker. This file is separate
// from Feather settings, backups, logs and LAN sync.
final class Credentials {
    private static final String STORE = "AndroidKeyStore";
    private static final String ALIAS = "feather.login.v1";
    private final SharedPreferences prefs;

    Credentials(Context context) {
        prefs = context.getSharedPreferences("login", Context.MODE_PRIVATE);
    }

    private KeyStore store() throws GeneralSecurityException, IOException {
        KeyStore store = KeyStore.getInstance(STORE);
        store.load(null);
        return store;
    }

    void forget() throws GeneralSecurityException, IOException {
        if (!prefs.edit().clear().commit()) throw new IOException();
        store().deleteEntry(ALIAS);
    }

    void save(String account, String password) throws GeneralSecurityException, IOException {
        SecretKey key = (SecretKey) store().getKey(ALIAS, null);
        if (key == null) {
            KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE);
            generator.init(new KeyGenParameterSpec.Builder(ALIAS,
                    KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .build());
            key = generator.generateKey();
        }
        Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
        cipher.init(Cipher.ENCRYPT_MODE, key);
        byte[] data = (account + "\n" + password).getBytes(StandardCharsets.UTF_8);
        try {
            byte[] encrypted = cipher.doFinal(data);
            if (!prefs.edit()
                    .putString("iv", Base64.encodeToString(cipher.getIV(), Base64.NO_WRAP))
                    .putString("data", Base64.encodeToString(encrypted, Base64.NO_WRAP))
                    .commit()) throw new IOException();
        } finally {
            Arrays.fill(data, (byte) 0);
        }
    }

    String[] read() throws GeneralSecurityException, IOException {
        if (!prefs.contains("data")) return null;
        SecretKey key = (SecretKey) store().getKey(ALIAS, null);
        if (key == null) throw new GeneralSecurityException();
        Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
        byte[] iv = Base64.decode(prefs.getString("iv", ""), Base64.NO_WRAP);
        cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(128, iv));
        byte[] data = cipher.doFinal(Base64.decode(prefs.getString("data", ""), Base64.NO_WRAP));
        try {
            String[] fields = new String(data, StandardCharsets.UTF_8).split("\n", 2);
            if (fields.length != 2) throw new IOException();
            return fields;
        } finally {
            Arrays.fill(data, (byte) 0);
        }
    }
}
