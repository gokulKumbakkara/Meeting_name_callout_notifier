# 🎙️ Meeting Name Callout Notifier
A Tkinter-based desktop application that records audio, transcribes it using Google Speech Recognition, and sends an SMS alert via Twilio when a specified name is detected.

## 📌 Description
This project is designed to provide a simple and effective way to receive notifications when a specific name is mentioned in a meeting or conversation. The application continuously records 10-second audio samples, transcribes them using Google Speech Recognition, and checks for the specified name. If the name is detected, it sends an SMS alert to a configured mobile number via Twilio.

## 📌 Features
- Records 10-second audio samples continuously
- Utilizes SpeechRecognition (Google API) for accurate transcription
- Detects if the specified name is mentioned in speech
- Sends SMS notification via Twilio API
- Features a simple Tkinter-based GUI for entering credentials and details

## 📦 Tech Stack
- **tkinter**: GUI framework for input fields and buttons
- **pyaudio**: Audio recording from microphone
- **wave**: Saving audio recordings in `.wav` format
- **speechrecognition**: Google API-based speech-to-text transcription
- **os**: File handling and process utilities
- **twilio**: Sending SMS alerts through Twilio API

## 📦 Installation
To install the required packages, run the following command:
```plain
pip install tkinter pyaudio wave SpeechRecognition twilio
```
Additionally, ensure you have the Google Speech Recognition API and Twilio API set up and configured.

## 📊 Usage
1. Run the application using `python meeting_name_callout_notifier.py`
2. Enter your Twilio API credentials and mobile number in the GUI
3. Specify the name you want to be notified about
4. The application will start recording and transcribing audio
5. If the specified name is detected, an SMS alert will be sent to the configured mobile number

## 🗂️ Folder Structure
```plain
Meeting_name_callout_notifier/
|---- meeting_name_callout_notifier.py
|---- README.md
```
The repository contains a single Python file, `meeting_name_callout_notifier.py`, which includes the entire application logic. The `README.md` file provides information about the project.

## 🤝 Contributing
To contribute to this project, please follow these steps:
1. Fork the repository
2. Make necessary changes and improvements
3. Submit a pull request with a detailed description of the changes
Ensure that your contributions align with the project's goals and functionality.